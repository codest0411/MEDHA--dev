use crate::approval::{ApprovalToken, ExecutionPlan};
use crate::intent::Intent;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Hard runtime bounds enforced per task.
pub const MAX_ACTIONS_PER_TASK: usize = 8;
pub const MAX_STALE_REOBSERVATIONS: usize = 1;
pub const MAX_BLIND_WRITE_RETRIES: usize = 0;

/// Request lifecycle phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPhase {
    Idle,
    Listening,
    Typing,
    Understanding,
    Clarifying,
    Preview,
    Approved,
    Running,
    Verifying,
    Completed,
    Failed,
    Cancelled,
    Partial,
}

impl TaskPhase {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled | Self::Partial)
    }
}

/// Terminal or intermediate outcome reported in `TaskRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskOutcome {
    pub result_id: Option<String>,
    pub verified_path: Option<String>,
    pub verified_sha256: Option<String>,
    pub bytes_written: Option<usize>,
    pub can_open: bool,
    pub can_show_in_folder: bool,
    pub summary: String,
    pub recovery_hint: Option<String>,
}

/// Structured event payload emitted to UI subscribers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskEvent {
    pub task_id: String,
    pub sequence: u64,
    pub phase: TaskPhase,
    pub short_message: String,
    pub progress: Option<u8>,
    pub result_id: Option<String>,
    pub error_code: Option<String>,
}

/// Cooperative cancellation handle shared across broker operations.
#[derive(Debug, Clone, Default)]
pub struct CancellationFlag {
    cancelled: Arc<AtomicBool>,
}

impl CancellationFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Complete state snapshot of a single M.E.D.H.A. task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub task_id: String,
    pub phase: TaskPhase,
    pub sequence: u64,
    pub command_text: String,
    pub parsed_intent: Option<Intent>,
    pub plan: Option<ExecutionPlan>,
    pub approval: Option<ApprovalToken>,
    pub outcome: Option<TaskOutcome>,
    pub error_code: Option<String>,
    pub short_message: String,
}

impl TaskRecord {
    pub fn new(task_id: String, command_text: String) -> Self {
        Self {
            task_id,
            phase: TaskPhase::Understanding,
            sequence: 1,
            command_text,
            parsed_intent: None,
            plan: None,
            approval: None,
            outcome: None,
            error_code: None,
            short_message: "Understanding command".to_string(),
        }
    }

    /// Advances the lifecycle phase and increments the monotonic sequence counter.
    pub fn transition(
        &mut self,
        next: TaskPhase,
        short_message: impl Into<String>,
        progress: Option<u8>,
        error_code: Option<String>,
    ) -> TaskEvent {
        self.phase = next;
        self.sequence = self.sequence.saturating_add(1);
        self.short_message = short_message.into();
        self.error_code = error_code.clone();

        TaskEvent {
            task_id: self.task_id.clone(),
            sequence: self.sequence,
            phase: self.phase,
            short_message: self.short_message.clone(),
            progress,
            result_id: self.outcome.as_ref().and_then(|o| o.result_id.clone()),
            error_code,
        }
    }
}
