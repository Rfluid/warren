use serde::{Deserialize, Serialize};

use crate::{Timestamp, WorkspaceId};

/// Decides what happens when the brain wants to fire an actuator.
///
/// Trust is **two-class**, not a single global default (see `docs/product/user-flows.md`):
///   - **Outward comms** (e.g. `whatsapp.send`, `discord.send`) — always
///     `RequireHuman`. Warren drafts, the human edits and approves, then warren
///     sends on the wire. This cannot be relaxed to silent send (safety invariant).
///   - **Internal work** (e.g. `git.commit`, `task.update`, `memory.write`) —
///     `Auto` by default, toggled to `RequireHuman` per task when the human
///     wants a checkpoint.
///
/// `default` is the fallback for an actuator no rule matches; choose it per the
/// class of the actuators it will cover.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalPolicy {
    pub rules: Vec<ApprovalRule>,
    /// Fallback when no rule matches.
    pub default: ApprovalDecision,
}

impl Default for ApprovalPolicy {
    /// The two-class default: internal work auto-runs, outward sends gate.
    /// Note the outward rules are advisory only — [`is_outward`] is enforced
    /// unconditionally in the approval engine, so they cannot be relaxed.
    fn default() -> Self {
        ApprovalPolicy {
            rules: vec![
                ApprovalRule {
                    actuator: "whatsapp.send".into(),
                    decision: ApprovalDecision::RequireHuman,
                },
                ApprovalRule {
                    actuator: "discord.send".into(),
                    decision: ApprovalDecision::RequireHuman,
                },
            ],
            default: ApprovalDecision::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRule {
    /// Actuator this rule targets (e.g. "git.commit", "whatsapp.send").
    pub actuator: String,
    pub decision: ApprovalDecision,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    /// Fire without asking.
    Auto,
    /// Queue for the human; do not fire until approved.
    RequireHuman,
    /// Never fire.
    Forbid,
}

/// True for actuators that act **outward** on the wire (send a message to a
/// human/channel). These ALWAYS require human approval and can never be relaxed
/// to silent send — the single most important safety invariant. The approval
/// engine enforces this regardless of any [`ApprovalPolicy`] entry.
pub fn is_outward(actuator: &str) -> bool {
    actuator.ends_with(".send")
        || matches!(actuator, "jira.comment" | "jira.transition" | "email.send")
        // Any wrapped-MCP act tool (`mcp:<server>.<tool>`). The proxy only ever
        // proposes tools the human put in `approval_tools`, so every `mcp:*`
        // request is gated and can never auto-fire.
        || actuator.starts_with("mcp:")
}

/// A side-effecting call the brain wants to make. Cannot execute until it
/// passes the approval gate. This is the safety core of Warren.
///
/// For outward sends this carries the **draft** the human edits before approving
/// (`draft`), the originating message/context (`source`), and the agent's
/// rationale (`reason`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub workspace: WorkspaceId,
    /// Actuator name, e.g. "whatsapp.send".
    pub actuator: String,
    /// Actuator arguments (the proposed message body, the diff to commit, ...).
    pub payload: serde_json::Value,
    pub state: ApprovalState,
    /// Editable draft text for outward sends; the human edits this before approve.
    #[serde(default)]
    pub draft: Option<String>,
    /// Human-readable rationale the agent attached.
    #[serde(default)]
    pub reason: Option<String>,
    /// Where the request came from (e.g. "sensor:discord#general", "task:abc").
    #[serde(default)]
    pub source: Option<String>,
    /// Reject-with-feedback text, surfaced back to the agent on its next read so
    /// it can revise. Set when a human rejects with a reason (F11). `None` while
    /// pending or on a bare reject.
    #[serde(default)]
    pub feedback: Option<String>,
    pub created_at: Timestamp,
    #[serde(default)]
    pub decided_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalState {
    Pending,
    Approved,
    Rejected,
    Executed,
    /// Policy forbade the call; it will never fire.
    Forbidden,
}
