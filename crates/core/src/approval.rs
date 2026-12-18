use crate::error::{MedhaError, Result};
use crate::policy::sha256_hex;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Discrete native broker actions inside an immutable execution plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ExecutionAction {
    StageAndCommitTxt,
    VerifyFileBytes,
    OpenApprovedTxt,
    PromptNativeFilePicker,
    CancelCurrentTask,
}

/// Scope binding recorded in the plan and approval token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanScope {
    FileWrite {
        parent_dir_identity: String,
        parent_display_path: String,
        dest_name: String,
        content_sha256: String,
        byte_len: usize,
        sync_warning: Option<String>,
    },
    FileRead {
        target_identity: String,
        target_display_path: String,
        expected_sha256: Option<String>,
    },
    UserCancel,
}

/// Immutable plan built by Rust after validation and before user Preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub plan_id: String,
    pub task_id: String,
    pub actions: Vec<ExecutionAction>,
    pub scope: PlanScope,
    pub draft_text: Option<String>,
    pub preview_summary: String,
}

/// Short-lived, single-use approval token cryptographically bound to the exact plan payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalToken {
    pub token_id: String,
    pub task_id: String,
    pub plan_digest_sha256: String,
    pub issued_at_ms: u64,
    pub expires_at_ms: u64,
    pub consumed: bool,
    pub invalidated: bool,
}

impl ExecutionPlan {
    /// Computes a deterministic digest over all binding fields of the plan:
    /// task ID, action list, exact bytes hash, parent directory identity,
    /// destination name, target identity, and scope.
    pub fn binding_digest(&self) -> String {
        let canonical = serde_json::to_vec(&(&self.task_id, &self.actions, &self.scope))
            .unwrap_or_default();
        sha256_hex(&canonical)
    }
}

impl ApprovalToken {
    /// Issues a new single-use approval token bound to `plan`.
    pub fn issue(plan: &ExecutionPlan, now_ms: u64, ttl_ms: u64) -> Self {
        Self {
            token_id: Uuid::new_v4().to_string(),
            task_id: plan.task_id.clone(),
            plan_digest_sha256: plan.binding_digest(),
            issued_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(ttl_ms),
            consumed: false,
            invalidated: false,
        }
    }

    /// Invalidates the token upon edit, cancellation, or target change.
    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    /// Verifies and consumes this token for `plan` at `now_ms`.
    /// Rejects replayed, invalidated, expired, or mismatched tokens.
    pub fn verify_and_consume(
        &mut self,
        supplied_token_id: &str,
        plan: &ExecutionPlan,
        now_ms: u64,
    ) -> Result<()> {
        if self.token_id != supplied_token_id {
            return Err(MedhaError::ApprovalInvalid(
                "Approval token ID does not match active preview.".to_string(),
            ));
        }
        if self.invalidated {
            return Err(MedhaError::ApprovalInvalid(
                "Approval token was invalidated by an edit, target change, or cancellation."
                    .to_string(),
            ));
        }
        if self.consumed {
            return Err(MedhaError::ApprovalConsumed(
                "Approval token has already been used.".to_string(),
            ));
        }
        if now_ms > self.expires_at_ms {
            return Err(MedhaError::ApprovalExpired(
                "Approval token expired; review and approve the plan again.".to_string(),
            ));
        }
        if self.task_id != plan.task_id || self.plan_digest_sha256 != plan.binding_digest() {
            return Err(MedhaError::ApprovalInvalid(
                "Plan payload changed after approval was issued.".to_string(),
            ));
        }
        self.consumed = true;
        Ok(())
    }
}
