use serde::{Deserialize, Serialize};

use crate::{AgentId, ApprovalPolicy, McpServer, SensorBinding};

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
    ///
    /// **Deprecated** in favor of [`Workspace::mcp_servers`] (a sensor is now a
    /// read-only wrapped MCP server). Kept so older registries still load and the
    /// legacy `warren sensor` path keeps working during migration. See
    /// `docs/engineering/mcp-proxy.md`.
    pub sensors: Vec<SensorBinding>,
    /// Upstream MCP servers warren fronts via the proxy gate (sensors/actuators).
    /// Read tools pass through (scoped); `wrap.approval_tools` gate as approvals.
    ///
    /// Source of truth is the workspace `.mcp.json` `warrenServers` key, not the
    /// registry: this field is populated from that file on load and is **never
    /// serialized back** to `registry.json` (`skip_serializing`). Legacy
    /// registry entries still deserialize (`default`) so they can be migrated.
    #[serde(default, skip_serializing)]
    pub mcp_servers: Vec<McpServer>,
    /// Per-action approval policy.
    pub approval_policy: ApprovalPolicy,
    /// Optional git remote URL warren auto-commits/pushes the workspace to.
    #[serde(default)]
    pub git_remote: Option<String>,
}

/// Machine-local state for the desktop app's "Update available" header chip.
/// Lives in `registry.json` (not git-synced) — a dismissal is per-machine, like
/// the rest of the registry. The chip re-appears for any release newer than the
/// dismissed one; `dismiss_all` mutes it (and the network check) entirely.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateState {
    /// The last release version dismissed via the chip's `×`, as a bare semver
    /// string ("0.1.18"). A newer release re-shows the chip. `None` = never
    /// dismissed.
    pub dismissed_version: Option<String>,
    /// Master switch. When true the chip never renders and the background
    /// release check is skipped (no GitHub request fires). Off by default.
    pub dismiss_all: bool,
}
