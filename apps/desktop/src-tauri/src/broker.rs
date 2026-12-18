//! Stateful Rust action broker coordinating lifecycle state, approval tokens,
//! Windows file operations, inference backends, and redacted SQLite storage.

use medha_core::{
    parse_typed_command, sha256_hex, validate_intent, validate_txt_leaf_name, ApprovalToken,
    CancellationFlag, ExecutionAction, ExecutionPlan, Intent, MedhaError, PlanScope, Result,
    TaskEvent, TaskOutcome, TaskPhase, TaskRecord, WriteMode,
};
use medha_inference::{default_model_catalog, ModelManifestEntry, TextGenerator, UnavailableInference};
use medha_storage::{now_unix_secs, RedactedDiagnostics, Storage, TaskLogEntry};
use medha_windows::{
    commit_approved_txt, find_txt_notes_in_roots, open_txt_in_trusted_viewer,
    pick_txt_file_native, resolve_destination_folder, resolve_non_colliding_name,
    reverify_artifact, show_in_folder, FaultInjection, ResolvedFolder, VerifiedFileArtifact,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const APPROVAL_TTL_MS: u64 = 5 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub theme: String,
    pub reduced_motion: bool,
    pub launcher_shortcut: String,
    pub stop_shortcut: String,
    pub history_enabled: bool,
    pub granted_folders: Vec<String>,
    pub voice_feedback_muted: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            reduced_motion: false,
            launcher_shortcut: "Ctrl+Space".to_string(),
            stop_shortcut: "Ctrl+Alt+Pause".to_string(),
            history_enabled: false,
            granted_folders: Vec::new(),
            voice_feedback_muted: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitResponse {
    pub task: TaskRecord,
    pub events: Vec<TaskEvent>,
}

pub struct BrokerState {
    pub storage: Storage,
    pub text_gen: Arc<dyn TextGenerator>,
    pub active_task: Option<TaskRecord>,
    pub active_cancel: Option<CancellationFlag>,
    pub active_folder: Option<ResolvedFolder>,
    pub last_verified: Option<VerifiedFileArtifact>,
    pub session_artifacts: HashMap<String, VerifiedFileArtifact>,
    pub model_catalog: Vec<ModelManifestEntry>,
    pub is_listening: bool,
}

impl BrokerState {
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            text_gen: Arc::new(UnavailableInference),
            active_task: None,
            active_cancel: None,
            active_folder: None,
            last_verified: None,
            session_artifacts: HashMap::new(),
            model_catalog: default_model_catalog(),
            is_listening: false,
        }
    }

    pub fn load_preferences(&self) -> Result<AppPreferences> {
        let mut prefs = AppPreferences::default();
        prefs.history_enabled = self.storage.is_history_enabled()?;
        if let Some(val) = self.storage.get_preference("ui_preferences")? {
            if let Ok(parsed) = serde_json::from_value::<AppPreferences>(val) {
                prefs = parsed;
                prefs.history_enabled = self.storage.is_history_enabled()?;
            }
        }
        Ok(prefs)
    }

    pub fn save_preferences(&self, prefs: &AppPreferences) -> Result<AppPreferences> {
        self.storage.set_history_enabled(prefs.history_enabled)?;
        let val = serde_json::to_value(prefs)
            .map_err(|e| MedhaError::Storage(format!("Invalid preferences: {e}")))?;
        self.storage.set_preference("ui_preferences", &val)?;
        self.load_preferences()
    }

    pub fn submit_text(
        &mut self,
        command_text: &str,
        override_folder: Option<&str>,
    ) -> Result<SubmitResponse> {
        let started = Instant::now();
        let task_id = Uuid::new_v4().to_string();
        let cancel = CancellationFlag::new();
        let mut task = TaskRecord::new(task_id.clone(), command_text.to_string());
        let mut events = Vec::new();

        let intent = parse_typed_command(command_text);
        if let Err(err) = validate_intent(&intent) {
            let ev = task.transition(
                TaskPhase::Failed,
                err.to_string(),
                None,
                Some(err.code().to_string()),
            );
            events.push(ev);
            self.record_redacted_outcome(&task, "validation_error", started);
            self.active_task = Some(task.clone());
            return Ok(SubmitResponse { task, events });
        }

        task.parsed_intent = Some(intent.clone());

        match intent {
            Intent::Cancel => {
                if let Some(prev_cancel) = &self.active_cancel {
                    prev_cancel.cancel();
                }
                if let Some(prev) = &mut self.active_task {
                    if let Some(tok) = &mut prev.approval {
                        tok.invalidate();
                    }
                    prev.transition(
                        TaskPhase::Cancelled,
                        "Active task cancelled.",
                        None,
                        Some("CANCELLED".to_string()),
                    );
                }
                let ev = task.transition(TaskPhase::Cancelled, "Cancelled.", None, None);
                events.push(ev);
                self.active_task = Some(task.clone());
                self.active_cancel = None;
                return Ok(SubmitResponse { task, events });
            }
            Intent::Clarify { question } => {
                let ev = task.transition(TaskPhase::Clarifying, question, None, None);
                events.push(ev);
            }
            Intent::Unsupported { reason } => {
                let ev = task.transition(
                    TaskPhase::Failed,
                    reason,
                    None,
                    Some("UNSUPPORTED_ACTION".to_string()),
                );
                events.push(ev);
            }
            Intent::InspectScreen { scope, .. } => {
                let ev = task.transition(
                    TaskPhase::Failed,
                    format!(
                        "Screen inspection ({scope:?}) is scheduled for Stage 4 after typed file and local model gates pass."
                    ),
                    None,
                    Some("STAGE_NOT_IMPLEMENTED".to_string()),
                );
                events.push(ev);
            }
            Intent::InvokeControl { label } => {
                let ev = task.transition(
                    TaskPhase::Failed,
                    format!(
                        "UI control invocation ('{label}') is scheduled for Stage 4 after screen consent gates pass."
                    ),
                    None,
                    Some("STAGE_NOT_IMPLEMENTED".to_string()),
                );
                events.push(ev);
            }
            Intent::WriteNote {
                name, mode, input, ..
            } => {
                let override_path = override_folder.map(PathBuf::from);
                let folder = match resolve_destination_folder(override_path.as_deref()) {
                    Ok(f) => f,
                    Err(e) => {
                        let ev = task.transition(
                            TaskPhase::Failed,
                            e.to_string(),
                            None,
                            Some(e.code().to_string()),
                        );
                        events.push(ev);
                        self.active_task = Some(task.clone());
                        return Ok(SubmitResponse { task, events });
                    }
                };

                let body = match mode {
                    WriteMode::Literal => input,
                    WriteMode::Generate => {
                        match self.text_gen.generate_paragraph(&task_id, &input, &cancel) {
                            Ok(text) => text,
                            Err(e) => {
                                let ev = task.transition(
                                    TaskPhase::Failed,
                                    e.to_string(),
                                    None,
                                    Some(e.code().to_string()),
                                );
                                events.push(ev);
                                self.active_task = Some(task.clone());
                                return Ok(SubmitResponse { task, events });
                            }
                        }
                    }
                };

                let (resolved_name, collided) =
                    resolve_non_colliding_name(&folder.path, &name)?;
                let content_sha = sha256_hex(body.as_bytes());
                let summary = if collided {
                    format!(
                        "'{name}' already exists; proposed '{resolved_name}' in {}",
                        folder.display_path
                    )
                } else {
                    format!("Create '{resolved_name}' in {}", folder.display_path)
                };

                let plan = ExecutionPlan {
                    plan_id: Uuid::new_v4().to_string(),
                    task_id: task_id.clone(),
                    actions: vec![
                        ExecutionAction::StageAndCommitTxt,
                        ExecutionAction::VerifyFileBytes,
                    ],
                    scope: PlanScope::FileWrite {
                        parent_dir_identity: folder.folder_identity.clone(),
                        parent_display_path: folder.display_path.clone(),
                        dest_name: resolved_name,
                        content_sha256: content_sha,
                        byte_len: body.len(),
                        sync_warning: folder.sync_warning.clone(),
                    },
                    draft_text: Some(body),
                    preview_summary: summary.clone(),
                };
                let token = ApprovalToken::issue(&plan, now_millis(), APPROVAL_TTL_MS);
                task.plan = Some(plan);
                task.approval = Some(token);
                self.active_folder = Some(folder);
                let ev = task.transition(TaskPhase::Preview, summary, None, None);
                events.push(ev);
            }
            Intent::OpenNote { reference } => {
                self.prepare_open_preview(&mut task, &mut events, &reference, override_folder)?;
            }
        }

        self.active_cancel = Some(cancel);
        self.active_task = Some(task.clone());
        Ok(SubmitResponse { task, events })
    }

    fn prepare_open_preview(
        &mut self,
        task: &mut TaskRecord,
        events: &mut Vec<TaskEvent>,
        reference: &str,
        override_folder: Option<&str>,
    ) -> Result<()> {
        if reference == "it" {
            let Some(last) = self.last_verified.clone() else {
                let ev = task.transition(
                    TaskPhase::Clarifying,
                    "No file has been verified in this session yet. Use 'Open a file' to choose a .txt file.",
                    None,
                    None,
                );
                events.push(ev);
                return Ok(());
            };
            if let Err(e) = reverify_artifact(&last) {
                let ev = task.transition(
                    TaskPhase::Failed,
                    e.to_string(),
                    None,
                    Some(e.code().to_string()),
                );
                events.push(ev);
                return Ok(());
            }
            let plan = ExecutionPlan {
                plan_id: Uuid::new_v4().to_string(),
                task_id: task.task_id.clone(),
                actions: vec![ExecutionAction::OpenApprovedTxt],
                scope: PlanScope::FileRead {
                    target_identity: last.file_identity.clone(),
                    target_display_path: last.display_path.clone(),
                    expected_sha256: Some(last.sha256.clone()),
                },
                draft_text: None,
                preview_summary: format!("Open verified file '{}'", last.display_path),
            };
            task.approval = Some(ApprovalToken::issue(&plan, now_millis(), APPROVAL_TTL_MS));
            task.plan = Some(plan);
            let ev = task.transition(
                TaskPhase::Preview,
                format!("Ready to open {}", last.file_name),
                None,
                None,
            );
            events.push(ev);
            return Ok(());
        }

        if reference == "picker" {
            match pick_txt_file_native() {
                Ok(Some(chosen)) => {
                    let display = chosen.to_string_lossy().to_string();
                    let plan = ExecutionPlan {
                        plan_id: Uuid::new_v4().to_string(),
                        task_id: task.task_id.clone(),
                        actions: vec![ExecutionAction::OpenApprovedTxt],
                        scope: PlanScope::FileRead {
                            target_identity: display.clone(),
                            target_display_path: display.clone(),
                            expected_sha256: None,
                        },
                        draft_text: None,
                        preview_summary: format!("Open selected file '{display}'"),
                    };
                    task.approval =
                        Some(ApprovalToken::issue(&plan, now_millis(), APPROVAL_TTL_MS));
                    task.plan = Some(plan);
                    let ev = task.transition(
                        TaskPhase::Preview,
                        format!("Open {display}"),
                        None,
                        None,
                    );
                    events.push(ev);
                }
                Ok(None) => {
                    let ev = task.transition(
                        TaskPhase::Cancelled,
                        "File selection cancelled.",
                        None,
                        None,
                    );
                    events.push(ev);
                }
                Err(e) => {
                    let ev = task.transition(
                        TaskPhase::Failed,
                        e.to_string(),
                        None,
                        Some(e.code().to_string()),
                    );
                    events.push(ev);
                }
            }
            return Ok(());
        }

        let query = reference.strip_prefix("find:").unwrap_or(reference);
        let mut search_roots = Vec::new();
        if let Some(ov) = override_folder {
            search_roots.push(PathBuf::from(ov));
        } else if let Ok(desktop) = resolve_destination_folder(None) {
            search_roots.push(desktop.path);
        }
        if let Ok(prefs) = self.load_preferences() {
            for g in prefs.granted_folders {
                search_roots.push(PathBuf::from(g));
            }
        }

        let matches = find_txt_notes_in_roots(&search_roots, query)?;
        if matches.is_empty() {
            let ev = task.transition(
                TaskPhase::Clarifying,
                format!("No matching .txt files found for '{query}' in granted folders. Try 'Open a file'."),
                None,
                None,
            );
            events.push(ev);
        } else if matches.len() == 1 {
            let chosen = &matches[0];
            let display = chosen.to_string_lossy().to_string();
            let plan = ExecutionPlan {
                plan_id: Uuid::new_v4().to_string(),
                task_id: task.task_id.clone(),
                actions: vec![ExecutionAction::OpenApprovedTxt],
                scope: PlanScope::FileRead {
                    target_identity: display.clone(),
                    target_display_path: display.clone(),
                    expected_sha256: None,
                },
                draft_text: None,
                preview_summary: format!("Open '{display}'"),
            };
            task.approval = Some(ApprovalToken::issue(&plan, now_millis(), APPROVAL_TTL_MS));
            task.plan = Some(plan);
            let ev = task.transition(TaskPhase::Preview, format!("Open {display}"), None, None);
            events.push(ev);
        } else {
            let names: Vec<String> = matches
                .iter()
                .take(5)
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            let ev = task.transition(
                TaskPhase::Clarifying,
                format!("Multiple matches found; specify which one: {}", names.join(" | ")),
                None,
                None,
            );
            events.push(ev);
        }
        Ok(())
    }

    /// Updates a pending `write_note` draft (text or filename), invalidating any prior token
    /// and issuing a freshly bound `ApprovalToken`.
    pub fn update_draft(
        &mut self,
        task_id: &str,
        new_name: &str,
        new_text: &str,
    ) -> Result<SubmitResponse> {
        validate_txt_leaf_name(new_name)?;
        if new_text.trim().is_empty() || new_text.len() > 64 * 1024 {
            return Err(MedhaError::Validation(
                "Draft text must be non-blank and at most 64 KiB.".to_string(),
            ));
        }

        let Some(task) = &mut self.active_task else {
            return Err(MedhaError::NotFound("No active task.".to_string()));
        };
        if task.task_id != task_id {
            return Err(MedhaError::Validation("Task ID mismatch.".to_string()));
        }
        if task.phase != TaskPhase::Preview {
            return Err(MedhaError::Validation(
                "Draft can only be edited while in Preview.".to_string(),
            ));
        }

        if let Some(old) = &mut task.approval {
            old.invalidate();
        }

        let Some(plan) = &mut task.plan else {
            return Err(MedhaError::Validation("Missing execution plan.".to_string()));
        };

        let new_sha = sha256_hex(new_text.as_bytes());
        if let PlanScope::FileWrite {
            ref mut dest_name,
            ref mut content_sha256,
            ref mut byte_len,
            ..
        } = plan.scope
        {
            *dest_name = new_name.to_string();
            *content_sha256 = new_sha;
            *byte_len = new_text.len();
        } else {
            return Err(MedhaError::Validation(
                "Active plan does not support draft editing.".to_string(),
            ));
        }
        plan.draft_text = Some(new_text.to_string());
        plan.preview_summary = format!("Save updated draft '{new_name}'");

        let fresh_token = ApprovalToken::issue(plan, now_millis(), APPROVAL_TTL_MS);
        task.approval = Some(fresh_token);
        let ev = task.transition(
            TaskPhase::Preview,
            "Draft updated; review and approve the new plan.",
            None,
            None,
        );
        Ok(SubmitResponse {
            task: task.clone(),
            events: vec![ev],
        })
    }

    /// Consumes a valid one-use approval token and executes the bounded plan.
    pub fn approve_plan(&mut self, task_id: &str, token_id: &str) -> Result<SubmitResponse> {
        let started = Instant::now();
        let Some(mut task) = self.active_task.take() else {
            return Err(MedhaError::NotFound("No active task to approve.".to_string()));
        };
        if task.task_id != task_id {
            self.active_task = Some(task);
            return Err(MedhaError::Validation("Task ID mismatch.".to_string()));
        }

        let mut events = Vec::new();
        let Some(plan) = task.plan.clone() else {
            self.active_task = Some(task);
            return Err(MedhaError::Validation("Task has no execution plan.".to_string()));
        };
        let Some(mut token) = task.approval.take() else {
            self.active_task = Some(task);
            return Err(MedhaError::ApprovalInvalid(
                "No approval token present.".to_string(),
            ));
        };

        if let Err(err) = token.verify_and_consume(token_id, &plan, now_millis()) {
            task.approval = Some(token);
            let ev = task.transition(
                TaskPhase::Failed,
                err.to_string(),
                None,
                Some(err.code().to_string()),
            );
            events.push(ev);
            self.active_task = Some(task.clone());
            return Ok(SubmitResponse { task, events });
        }
        task.approval = Some(token);

        events.push(task.transition(TaskPhase::Approved, "Plan approved", Some(20), None));
        events.push(task.transition(TaskPhase::Running, "Executing bounded plan", Some(55), None));

        let cancel = self.active_cancel.clone().unwrap_or_default();

        match &plan.scope {
            PlanScope::FileWrite { .. } => {
                let Some(folder) = self.active_folder.clone() else {
                    let err = MedhaError::Validation("Missing resolved destination folder.".to_string());
                    events.push(task.transition(
                        TaskPhase::Failed,
                        err.to_string(),
                        None,
                        Some(err.code().to_string()),
                    ));
                    self.active_task = Some(task.clone());
                    return Ok(SubmitResponse { task, events });
                };
                let draft = plan.draft_text.clone().unwrap_or_default();
                events.push(task.transition(
                    TaskPhase::Verifying,
                    "Verifying written bytes and SHA-256",
                    Some(85),
                    None,
                ));

                match commit_approved_txt(&folder, &plan, &draft, &cancel, FaultInjection::None) {
                    Ok(artifact) => {
                        let outcome = TaskOutcome {
                            result_id: Some(artifact.id.clone()),
                            verified_path: Some(artifact.display_path.clone()),
                            verified_sha256: Some(artifact.sha256.clone()),
                            bytes_written: Some(artifact.byte_len),
                            can_open: true,
                            can_show_in_folder: true,
                            summary: format!(
                                "Saved and verified {} ({} bytes).",
                                artifact.file_name, artifact.byte_len
                            ),
                            recovery_hint: None,
                        };
                        task.outcome = Some(outcome);
                        self.last_verified = Some(artifact.clone());
                        self.session_artifacts.insert(artifact.id.clone(), artifact);
                        events.push(task.transition(
                            TaskPhase::Completed,
                            "Saved and verified",
                            Some(100),
                            None,
                        ));
                        self.record_redacted_outcome(&task, "COMPLETED", started);
                    }
                    Err(err) => {
                        let next_phase = match err {
                            MedhaError::Cancelled(_) => TaskPhase::Cancelled,
                            MedhaError::PartialCommit(_) => TaskPhase::Partial,
                            _ => TaskPhase::Failed,
                        };
                        task.outcome = Some(TaskOutcome {
                            result_id: None,
                            verified_path: None,
                            verified_sha256: None,
                            bytes_written: None,
                            can_open: false,
                            can_show_in_folder: false,
                            summary: err.to_string(),
                            recovery_hint: Some(
                                "Your draft remains in the editor. Choose a different name or local folder and approve again."
                                    .to_string(),
                            ),
                        });
                        events.push(task.transition(
                            next_phase,
                            err.to_string(),
                            None,
                            Some(err.code().to_string()),
                        ));
                        self.record_redacted_outcome(&task, err.code(), started);
                    }
                }
            }
            PlanScope::FileRead {
                target_display_path,
                ..
            } => {
                let target_path = PathBuf::from(target_display_path);
                match open_txt_in_trusted_viewer(&target_path) {
                    Ok(()) => {
                        task.outcome = Some(TaskOutcome {
                            result_id: None,
                            verified_path: Some(target_display_path.clone()),
                            verified_sha256: None,
                            bytes_written: None,
                            can_open: true,
                            can_show_in_folder: true,
                            summary: format!("Opened {target_display_path}"),
                            recovery_hint: None,
                        });
                        events.push(task.transition(
                            TaskPhase::Completed,
                            "Opened verified text file",
                            Some(100),
                            None,
                        ));
                        self.record_redacted_outcome(&task, "COMPLETED", started);
                    }
                    Err(err) => {
                        events.push(task.transition(
                            TaskPhase::Failed,
                            err.to_string(),
                            None,
                            Some(err.code().to_string()),
                        ));
                        self.record_redacted_outcome(&task, err.code(), started);
                    }
                }
            }
            PlanScope::UserCancel => {
                events.push(task.transition(TaskPhase::Cancelled, "Cancelled", None, None));
            }
        }

        self.active_task = Some(task.clone());
        Ok(SubmitResponse { task, events })
    }

    pub fn cancel_task(&mut self, task_id: Option<&str>) -> Result<Option<SubmitResponse>> {
        if let Some(flag) = &self.active_cancel {
            flag.cancel();
        }
        let Some(task) = &mut self.active_task else {
            return Ok(None);
        };
        if let Some(req_id) = task_id {
            if task.task_id != req_id {
                return Err(MedhaError::Validation("Task ID mismatch.".to_string()));
            }
        }
        if let Some(tok) = &mut task.approval {
            tok.invalidate();
        }
        if !task.phase.is_terminal() {
            let ev = task.transition(
                TaskPhase::Cancelled,
                "Cancelled by user.",
                None,
                Some("CANCELLED".to_string()),
            );
            return Ok(Some(SubmitResponse {
                task: task.clone(),
                events: vec![ev],
            }));
        }
        Ok(Some(SubmitResponse {
            task: task.clone(),
            events: Vec::new(),
        }))
    }

    pub fn open_result(&self, result_id: &str, action: &str) -> Result<String> {
        let artifact = self
            .session_artifacts
            .get(result_id)
            .ok_or_else(|| MedhaError::NotFound("Result artifact not found in session.".to_string()))?;

        reverify_artifact(artifact)?;
        match action {
            "open" => {
                open_txt_in_trusted_viewer(&artifact.path)?;
                Ok(format!("Opened {}", artifact.file_name))
            }
            "show_in_folder" => {
                show_in_folder(&artifact.path)?;
                Ok(format!("Revealed {} in Explorer", artifact.file_name))
            }
            _ => Err(MedhaError::Validation("Unsupported result action.".to_string())),
        }
    }

    pub fn clear_history(&self) -> Result<usize> {
        self.storage.clear_history()
    }

    pub fn diagnostics(&self) -> Result<RedactedDiagnostics> {
        self.storage.export_redacted_diagnostics()
    }

    fn record_redacted_outcome(&self, task: &TaskRecord, result_code: &str, started: Instant) {
        let intent_kind = match &task.parsed_intent {
            Some(Intent::WriteNote { .. }) => "write_note",
            Some(Intent::OpenNote { .. }) => "open_note",
            Some(Intent::InspectScreen { .. }) => "inspect_screen",
            Some(Intent::InvokeControl { .. }) => "invoke_control",
            Some(Intent::Clarify { .. }) => "clarify",
            Some(Intent::Unsupported { .. }) => "unsupported",
            Some(Intent::Cancel) => "cancel",
            None => "unknown",
        };
        let entry = TaskLogEntry {
            id: task.task_id.clone(),
            time: now_unix_secs(),
            intent_kind: intent_kind.to_string(),
            duration_ms: started.elapsed().as_millis() as i64,
            result_code: result_code.to_string(),
        };
        let _ = self.storage.record_task_if_opted_in(&entry);
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_slice_literal_save_edit_approve_verify_and_open_it_guard() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dir_str = dir.path().to_string_lossy().to_string();
        let db = Storage::open_in_memory().expect("db");
        let mut broker = BrokerState::new(db);

        // Step 1: submit literal note
        let resp = broker
            .submit_text(
                "Write \"Original draft\" to Life.txt on desktop",
                Some(&dir_str),
            )
            .expect("submit");
        assert_eq!(resp.task.phase, TaskPhase::Preview);
        let old_token = resp
            .task
            .approval
            .as_ref()
            .expect("token")
            .token_id
            .clone();

        // Step 2: edit draft invalidates old token
        let edited = broker
            .update_draft(&resp.task.task_id, "Life.txt", "Approved edited text")
            .expect("edit");
        let new_token = edited
            .task
            .approval
            .as_ref()
            .expect("new token")
            .token_id
            .clone();
        assert_ne!(old_token, new_token);

        let replay_old = broker
            .approve_plan(&resp.task.task_id, &old_token)
            .expect("old token rejected in task state");
        assert_eq!(replay_old.task.phase, TaskPhase::Failed);

        // Re-submit and approve cleanly
        let resp2 = broker
            .submit_text(
                "Write \"Approved edited text\" to Life.txt on desktop",
                Some(&dir_str),
            )
            .expect("submit2");
        let tid2 = resp2.task.task_id.clone();
        let tok2 = resp2.task.approval.expect("tok2").token_id;
        let done = broker.approve_plan(&tid2, &tok2).expect("approve");
        assert_eq!(done.task.phase, TaskPhase::Completed);
        let saved_path = dir.path().join("Life.txt");
        assert_eq!(
            std::fs::read_to_string(&saved_path).expect("read"),
            "Approved edited text"
        );

        // Step 3: "open it" resolves last verified artifact in memory
        let open_it = broker.submit_text("Open it.", None).expect("open it");
        assert_eq!(open_it.task.phase, TaskPhase::Preview);

        // Step 4: collision suggests Life (2).txt
        let collide = broker
            .submit_text("Write \"Second\" to Life.txt on desktop", Some(&dir_str))
            .expect("collide");
        assert!(collide.task.short_message.contains("Life (2).txt"));
    }
}
