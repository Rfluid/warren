use serde::{Deserialize, Serialize};

use crate::{AgentId, Timestamp, WorkspaceId};

/// A named, reusable unit of agent work: a prompt (+ optional agent flags) that
/// can be run any time on demand or fired by a [`Schedule`]. Workflows are
/// durable, git-synced state like tasks/schedules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub workspace: WorkspaceId,
    /// Human-readable name (e.g. "nightly dep update").
    pub name: String,
    /// The prompt/command handed to the agent runner.
    pub command: String,
    /// Extra CLI flags passed to the agent binary on each run (e.g.
    /// `--dangerously-skip-permissions`). Inserted before warren's own
    /// `--session-id`/`-p` flags.
    #[serde(default)]
    pub args: Vec<String>,
    /// Which agent backend runs this workflow. `None` = use the workspace's
    /// agent. A [`Schedule`] firing this workflow may override it further.
    #[serde(default)]
    pub agent_ref: Option<AgentId>,
    pub created_at: Timestamp,
    #[serde(default)]
    pub updated_at: Timestamp,
}

/// A cron-like schedule entry: runs a [`Workflow`] in the workspace on a tick.
/// Scheduled output follows the task's own commit/approval setting (F7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub id: String,
    pub workspace: WorkspaceId,
    /// What this entry does, human-readable (e.g. "nightly dep update").
    pub name: String,
    pub spec: ScheduleSpec,
    /// The workflow this schedule runs when due.
    pub workflow_id: String,
    /// Which agent backend runs this schedule. `None` = fall back to the
    /// workflow's agent, then the workspace's. Overrides the workflow's choice.
    #[serde(default)]
    pub agent_ref: Option<AgentId>,
    pub enabled: bool,
    /// Wake the machine from suspend so this run fires on time. Backed by an
    /// RTC-wake system timer (see `warren timer wake-sync`). Only wakes from
    /// suspend/sleep — NOT from a full power-off (that needs a BIOS RTC alarm
    /// or Wake-on-LAN).
    #[serde(default)]
    pub wake: bool,
    /// Last fired (unix seconds), or None if never.
    #[serde(default)]
    pub last_run: Option<Timestamp>,
    pub created_at: Timestamp,
}

/// When a [`Schedule`] is due. Stored as a standard 5-field cron expression
/// (minute hour day-of-month month day-of-week), all UTC.
/// Examples: `*/5 * * * *` (every 5 min), `30 9 * * *` (daily at 09:30 UTC).
/// Evaluation lives in `warren-core::scheduler` (requires the cron crate).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleSpec {
    pub expr: String,
}

impl ScheduleSpec {
    pub fn new(expr: impl Into<String>) -> Self {
        Self { expr: expr.into() }
    }
}
