//! Shared domain types for Warren.
//!
//! These model the three core concerns kept deliberately separate
//! (see `docs/engineering/architecture.md`):
//!   - **Sensors** observe communications (pull-only, never act).
//!   - **Actuators** perform side effects (gated by the approval queue).
//!   - **Brain** = Claude agents that read sensor output and propose actuator calls.
//!
//! Persistence rule: durable state (tasks, approvals, schedules, config) lives
//! in SQLite and is **git-synced as text** — serialized to diffable files and
//! the `.db` rebuilt locally on pull. The only ephemeral, rebuildable piece is
//! the memory recall index. See `docs/engineering/data-model.md`.

use serde::{Deserialize, Serialize};

/// Stable identifier for a workspace (e.g. "work", "personal").
pub type WorkspaceId = String;

/// Unix epoch seconds (UTC). Warren stores all timestamps this way so they are
/// trivially diffable as text and need no date library.
pub type Timestamp = i64;

/// A workspace is the isolation boundary: its own config, agent, permitted
/// sensors, approval policy, and git remotes. The agent can only ever see
/// conversations bound to the workspace it runs in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub display_name: String,
    /// Path to the workspace git repo (the durable store / "git as DB").
    pub repo_path: String,
    /// Which agent backend runs in this workspace. `None` = use the default
    /// agent from the registry (kept optional so older registries still load).
    /// The agent's command carries its own login/config (e.g. `CLAUDE_CONFIG_DIR`).
    #[serde(default)]
    pub agent_ref: Option<AgentId>,
    /// Sensors permitted for this workspace. Empty = the agent observes nothing.
    pub sensors: Vec<SensorBinding>,
    /// Per-action approval policy.
    pub approval_policy: ApprovalPolicy,
    /// Optional git remote URL warren auto-commits/pushes the workspace to.
    #[serde(default)]
    pub git_remote: Option<String>,
}

/// Stable identifier for an agent backend (e.g. "claude").
pub type AgentId = String;

/// The kind of agent backend. Only Claude Code is supported today; the enum
/// exists so adding more backends later is a non-breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    ClaudeCode,
}

impl AgentKind {
    /// All currently-supported kinds (drives the UI picker).
    pub fn supported() -> &'static [AgentKind] {
        &[AgentKind::ClaudeCode]
    }

    /// Parse from the CLI/string form (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
            "claudecode" | "claude" => Some(Self::ClaudeCode),
            _ => None,
        }
    }

    /// Human-readable label.
    pub fn label(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
        }
    }

    /// Default launch command for this backend.
    pub fn default_command(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
        }
    }

    /// Asset path of this backend's icon (resolved by the UI's asset source).
    pub fn icon(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "icons/claude.svg",
        }
    }
}

/// A runnable agent backend: which tool to launch and how. Agents are machine-
/// local (live in the registry, not a workspace) and reusable across workspaces.
/// The login/subscription stays on the workspace ([`CredentialRef`]); an agent
/// decides *which* binary runs and *how* it is invoked — including its own
/// login/config (e.g. via a `CLAUDE_CONFIG_DIR=… claude` command).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: AgentId,
    pub display_name: String,
    pub kind: AgentKind,
    /// Launch command (e.g. `claude`, or a custom wrapper/path).
    pub command: String,
    /// Whether this is the default agent for new workspaces.
    #[serde(default)]
    pub is_default: bool,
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

impl SensorKind {
    /// Parse from the CLI/string form (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "discord" => Some(Self::Discord),
            "whatsapp" => Some(Self::WhatsApp),
            "jira" => Some(Self::Jira),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::WhatsApp => "whatsapp",
            Self::Jira => "jira",
        }
    }
}

/// Last-seen cursor for an incremental sensor poll, scoped to one binding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorCursor {
    pub workspace: WorkspaceId,
    pub kind: SensorKind,
    /// Adapter-specific scope key (channel id, chat jid, ...).
    pub scope_key: String,
    /// Opaque last-seen message id; the next poll fetches strictly after this.
    pub last_seen: Option<String>,
    pub updated_at: Timestamp,
}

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
    /// Per-task trust toggle (F10): when false, this task's actuator calls gate
    /// for human approval even if policy would auto-fire them. Outward sends
    /// always gate regardless. Default true (auto).
    #[serde(default = "default_true")]
    pub auto: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

fn default_true() -> bool {
    true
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

impl TaskState {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "open" => Some(Self::Open),
            "inprogress" | "in_progress" | "in-progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            "dropped" => Some(Self::Dropped),
            _ => None,
        }
    }
}

/// A cron-like schedule entry: agent work that runs in the workspace on a tick.
/// Scheduled output follows the task's own commit/approval setting (F7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub id: String,
    pub workspace: WorkspaceId,
    /// What this entry does, human-readable (e.g. "nightly dep update").
    pub name: String,
    pub spec: ScheduleSpec,
    /// The prompt/command handed to the agent runner when due.
    pub command: String,
    pub enabled: bool,
    /// Last fired (unix seconds), or None if never.
    #[serde(default)]
    pub last_run: Option<Timestamp>,
    pub created_at: Timestamp,
}

/// When a [`Schedule`] is due. Times are UTC to stay date-library-free.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleSpec {
    /// Fire every N minutes since the last run (or immediately if never run).
    EveryMinutes { minutes: u64 },
    /// Fire daily at HH:MM UTC.
    DailyAt { hour: u8, minute: u8 },
}

impl ScheduleSpec {
    /// Next scheduled fire time (unix seconds, UTC) given the last run and now.
    pub fn next_run(&self, last_run: Option<Timestamp>, now: Timestamp) -> Timestamp {
        match *self {
            ScheduleSpec::EveryMinutes { minutes } => {
                let step = (minutes.max(1) * 60) as i64;
                match last_run {
                    Some(last) => last + step,
                    None => now,
                }
            }
            ScheduleSpec::DailyAt { hour, minute } => {
                let secs_into_day = (hour as i64) * 3600 + (minute as i64) * 60;
                let midnight = now - now.rem_euclid(86_400);
                let target = midnight + secs_into_day;
                if target <= now {
                    target + 86_400
                } else {
                    target
                }
            }
        }
    }

    /// Whether this schedule is due to fire at `now`.
    pub fn is_due(&self, last_run: Option<Timestamp>, now: Timestamp) -> bool {
        match *self {
            ScheduleSpec::EveryMinutes { .. } => self.next_run(last_run, now) <= now,
            ScheduleSpec::DailyAt { hour, minute } => {
                let secs_into_day = (hour as i64) * 3600 + (minute as i64) * 60;
                let midnight = now - now.rem_euclid(86_400);
                let today_target = midnight + secs_into_day;
                // Due if we've passed today's target and haven't already run since it.
                now >= today_target && last_run.map(|l| l < today_target).unwrap_or(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outward_classification() {
        assert!(is_outward("whatsapp.send"));
        assert!(is_outward("discord.send"));
        assert!(is_outward("email.send"));
        assert!(!is_outward("git.commit"));
        assert!(!is_outward("task.update"));
        assert!(!is_outward("memory.write"));
    }

    #[test]
    fn every_minutes_next_run() {
        let spec = ScheduleSpec::EveryMinutes { minutes: 10 };
        assert_eq!(spec.next_run(None, 1000), 1000);
        assert_eq!(spec.next_run(Some(1000), 1000), 1600);
        assert!(spec.is_due(Some(1000), 1600));
        assert!(!spec.is_due(Some(1000), 1599));
    }

    #[test]
    fn daily_at_next_run() {
        // now = exactly midnight UTC of some day.
        let midnight = 1_700_000_000 - (1_700_000_000i64).rem_euclid(86_400);
        let spec = ScheduleSpec::DailyAt { hour: 7, minute: 0 };
        let target = midnight + 7 * 3600;
        assert_eq!(spec.next_run(None, midnight), target);
        // After today's 7am with no prior run → due.
        assert!(spec.is_due(None, target + 60));
        // Already ran after today's target → not due.
        assert!(!spec.is_due(Some(target + 1), target + 60));
    }
}
