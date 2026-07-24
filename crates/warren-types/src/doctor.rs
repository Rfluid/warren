// ---- doctor (workspace health) ------------------------------------------

use serde::{Deserialize, Serialize};

use crate::WorkspaceId;

/// The result of running the workspace doctor: one entry per check.
/// See `docs/engineering/doctor.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub workspace: WorkspaceId,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    /// True if any check failed (drives a non-zero CLI exit).
    pub fn has_failures(&self) -> bool {
        self.checks.iter().any(|c| c.status == CheckStatus::Fail)
    }
}

/// One workspace health check + how to resolve it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    /// Stable id, e.g. "mcp.proxy-entries-match-registry".
    pub id: String,
    pub title: String,
    pub severity: Severity,
    pub status: CheckStatus,
    /// What exactly is wrong (paths, values), human-readable.
    pub detail: String,
    pub fix: Fix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

/// How a failed check can be resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "prompt", rename_all = "snake_case")]
pub enum Fix {
    /// Nothing to fix (informational / already ok).
    None,
    /// `engine.doctor_fix(ws, check_id)` resolves it deterministically.
    Deterministic,
    /// Not safely automatable — a ready agent prompt the human copies to the
    /// workspace agent (which runs `doctor_fix` over MCP).
    AgentPrompt(String),
}
