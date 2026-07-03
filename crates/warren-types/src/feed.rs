use serde::{Deserialize, Serialize};

use crate::{Timestamp, WorkspaceId};

/// A **Brief**: a read-only digest the agent posts to the workspace **Feed**.
///
/// The Feed is a third agent-output class beside [`Task`](crate::Task)
/// (actionable work) and [`ApprovalRequest`](crate::ApprovalRequest) (gated
/// outward sends): a brief is something the agent
/// wants the human to *read* — a metrics recap, a dashboard summary, a digest of
/// a conversation — with no action and no gate. The agent gathers the material
/// through whatever workspace MCP read tools exist; warren only stores the brief
/// and surfaces it. Posting one is internal work (auto), never an outward send.
///
/// Durable: lives in SQLite and is git-synced as text (`state/feed.json`) so it
/// survives and syncs across devices, exactly like a [`Task`](crate::Task).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Brief {
    pub id: String,
    pub workspace: WorkspaceId,
    pub title: String,
    /// Markdown body — the recap / analysis itself.
    pub body: String,
    /// Where it came from (e.g. "schedule:sch_x", "agent", "human"), for traceability.
    pub source: String,
    /// Free-form labels for filtering (e.g. ["sales", "daily"]).
    #[serde(default)]
    pub tags: Vec<String>,
    /// When the human marked it read (unix seconds), or None while unread.
    #[serde(default)]
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
