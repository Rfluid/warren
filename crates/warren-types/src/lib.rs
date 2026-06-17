//! Shared domain types for Warren.
//!
//! These model the three core concerns kept deliberately separate
//! (see `docs/architecture.md`):
//!   - **Sensors** observe communications (pull-only, never act).
//!   - **Actuators** perform side effects (gated by the approval queue).
//!   - **Brain** = Claude agents that read sensor output and propose actuator calls.
//!
//! Persistence rule: durable state (tasks, approvals, schedules, config) lives
//! in SQLite and is **git-synced as text** — serialized to diffable files and
//! the `.db` rebuilt locally on pull. The only ephemeral, rebuildable piece is
//! the memory recall index. See `docs/data-model.md`.

use serde::{Deserialize, Serialize};

/// Stable identifier for a workspace (e.g. "work", "personal").
pub type WorkspaceId = String;

/// A workspace is the isolation boundary: its own config, credential/subscription,
/// permitted sensors, approval policy, and git remotes. The agent can only ever
/// see conversations bound to the workspace it runs in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub display_name: String,
    /// Path to the workspace git repo (the durable store / "git as DB").
    pub repo_path: String,
    /// Which Claude credential/subscription this workspace authenticates with.
    pub credential_ref: CredentialRef,
    /// Sensors permitted for this workspace. Empty = the agent observes nothing.
    pub sensors: Vec<SensorBinding>,
    /// Per-action approval policy.
    pub approval_policy: ApprovalPolicy,
}

/// Points at a Claude credential. Distinct workspaces may use distinct subscriptions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialRef {
    /// Opaque handle resolved by warren-core to an isolated credential/config dir.
    pub name: String,
}

/// Binds a sensor adapter to a workspace, scoping exactly what it may observe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorBinding {
    pub kind: SensorKind,
    /// Adapter-specific scope (channel ids, chat names, Jira JQL, ...).
    /// The agent never sees anything outside this scope.
    pub scope: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SensorKind {
    Discord,
    WhatsApp,
    Jira,
}

/// Decides what happens when the brain wants to fire an actuator.
///
/// Trust is **two-class**, not a single global default (see `docs/user-flows.md`):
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

/// A side-effecting call the brain wants to make. Cannot execute until it
/// passes the approval gate. This is the safety core of Warren.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub workspace: WorkspaceId,
    /// Actuator name, e.g. "whatsapp.send".
    pub actuator: String,
    /// Actuator arguments (the proposed message body, the diff to commit, ...).
    pub payload: serde_json::Value,
    pub state: ApprovalState,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalState {
    Pending,
    Approved,
    Rejected,
    Executed,
}

/// A unit of work in a workspace's task list. May be born from sensor output
/// (the brain reading a message), created by the human, or asked for via the
/// agent. Durable: lives in SQLite and is git-synced as text so it survives and
/// syncs across devices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub workspace: WorkspaceId,
    pub title: String,
    pub detail: String,
    pub state: TaskState,
    /// Where this came from (sensor + source ref, or "human"/"agent"), for traceability.
    pub source: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    /// Proposed or open; not yet being worked.
    Open,
    /// Warren (or the human) is actively working it.
    InProgress,
    /// Finished; an audit entry records what warren did.
    Done,
    /// Dropped (e.g. rejected by the human).
    Dropped,
}
