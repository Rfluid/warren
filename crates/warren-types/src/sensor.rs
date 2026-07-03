use serde::{Deserialize, Serialize};

use crate::{Timestamp, WorkspaceId};

/// Binds a sensor adapter to a workspace, scoping exactly what it may observe.
///
/// **Deprecated** — superseded by [`McpServer`](crate::McpServer); see
/// `docs/engineering/mcp-proxy.md`.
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
