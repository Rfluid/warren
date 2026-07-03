use serde::{Deserialize, Serialize};

use crate::{default_true, Timestamp, WorkspaceId};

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
