//! Core deterministic parser, intent validation, policy engine,
//! immutable execution plans, one-use approval binding, and lifecycle state machine.

pub mod approval;
pub mod error;
pub mod intent;
pub mod lifecycle;
pub mod parser;
pub mod policy;

pub use approval::{ApprovalToken, ExecutionAction, ExecutionPlan, PlanScope};
pub use error::{MedhaError, Result};
pub use intent::{Intent, NoteRoot, ScreenScope, WriteMode};
pub use lifecycle::{
    CancellationFlag, TaskEvent, TaskOutcome, TaskPhase, TaskRecord, MAX_ACTIONS_PER_TASK,
    MAX_BLIND_WRITE_RETRIES, MAX_STALE_REOBSERVATIONS,
};
pub use parser::parse_typed_command;
pub use policy::{
    check_plan_policy, next_collision_filename, sha256_hex, validate_intent, validate_txt_leaf_name,
    PolicyContext,
};
