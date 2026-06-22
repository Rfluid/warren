//! Error type for warren-core.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("workspace not found: {0}")]
    WorkspaceNotFound(String),

    #[error("workspace already exists: {0}")]
    WorkspaceExists(String),

    #[error("approval request not found: {0}")]
    ApprovalNotFound(String),

    #[error("task not found: {0}")]
    TaskNotFound(String),

    #[error("brief not found: {0}")]
    BriefNotFound(String),

    #[error("schedule not found: {0}")]
    ScheduleNotFound(String),

    #[error("workflow not found: {0}")]
    WorkflowNotFound(String),

    #[error("workflow {0} is in use by a schedule")]
    WorkflowInUse(String),

    #[error("approval {0} is not pending (state: {1})")]
    ApprovalNotPending(String, String),

    /// An outward (`*.send`) actuator was configured/asked to auto-fire. This is
    /// the safety invariant and is always rejected.
    #[error(
        "outward actuator '{0}' cannot auto-fire: outward sends always require human approval"
    )]
    OutwardCannotAuto(String),

    #[error("actuator '{0}' is forbidden by policy")]
    Forbidden(String),

    #[error("unknown actuator: {0}")]
    UnknownActuator(String),

    #[error("git: {0}")]
    Git(String),

    #[error("docker: {0}")]
    Docker(String),

    #[error("invalid input: {0}")]
    Invalid(String),

    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
