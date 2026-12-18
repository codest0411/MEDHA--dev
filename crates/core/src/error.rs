use thiserror::Error;

/// Structured errors across the M.E.D.H.A. core broker and policy boundary.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MedhaError {
    #[error("VALIDATION_FAILED: {0}")]
    Validation(String),

    #[error("POLICY_DENIED: {0}")]
    PolicyDenied(String),

    #[error("APPROVAL_INVALID: {0}")]
    ApprovalInvalid(String),

    #[error("APPROVAL_EXPIRED: {0}")]
    ApprovalExpired(String),

    #[error("APPROVAL_CONSUMED: {0}")]
    ApprovalConsumed(String),

    #[error("SCOPE_DENIED: {0}")]
    ScopeDenied(String),

    #[error("DESTINATION_COLLISION: {0}")]
    Collision(String),

    #[error("CANCELLED: {0}")]
    Cancelled(String),

    #[error("STALE_TARGET: {0}")]
    StaleTarget(String),

    #[error("VERIFICATION_FAILED: {0}")]
    VerificationFailed(String),

    #[error("PARTIAL_COMMIT: {0}")]
    PartialCommit(String),

    #[error("MODEL_UNAVAILABLE: {0}")]
    ModelUnavailable(String),

    #[error("NOT_FOUND: {0}")]
    NotFound(String),

    #[error("IO_ERROR: {0}")]
    Io(String),

    #[error("STORAGE_ERROR: {0}")]
    Storage(String),
}

impl MedhaError {
    /// Machine-readable error code emitted in structured `TaskEvent` payloads.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "VALIDATION_FAILED",
            Self::PolicyDenied(_) => "POLICY_DENIED",
            Self::ApprovalInvalid(_) => "APPROVAL_INVALID",
            Self::ApprovalExpired(_) => "APPROVAL_EXPIRED",
            Self::ApprovalConsumed(_) => "APPROVAL_CONSUMED",
            Self::ScopeDenied(_) => "SCOPE_DENIED",
            Self::Collision(_) => "DESTINATION_COLLISION",
            Self::Cancelled(_) => "CANCELLED",
            Self::StaleTarget(_) => "STALE_TARGET",
            Self::VerificationFailed(_) => "VERIFICATION_FAILED",
            Self::PartialCommit(_) => "PARTIAL_COMMIT",
            Self::ModelUnavailable(_) => "MODEL_UNAVAILABLE",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Io(_) => "IO_ERROR",
            Self::Storage(_) => "STORAGE_ERROR",
        }
    }
}

pub type Result<T> = std::result::Result<T, MedhaError>;
