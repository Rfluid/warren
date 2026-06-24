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

use std::collections::BTreeMap;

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

/// Stable identifier for an agent backend (e.g. "claude").
pub type AgentId = String;

/// The kind of agent backend. Each kind carries its own launch conventions
/// (session flags, how the prompt is delivered); see [`Agent::prompt_delivery`].
/// `Custom` is the escape hatch — an arbitrary command whose launch behavior is
/// described explicitly by [`Agent::custom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    Custom,
}

impl AgentKind {
    /// All currently-supported kinds (drives the UI picker).
    pub fn supported() -> &'static [AgentKind] {
        &[AgentKind::ClaudeCode, AgentKind::Codex, AgentKind::Custom]
    }

    /// Parse from the CLI/string form (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
            "claudecode" | "claude" => Some(Self::ClaudeCode),
            "codex" | "openaicodex" => Some(Self::Codex),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// Human-readable label.
    pub fn label(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Custom => "Custom",
        }
    }

    /// Default launch command for this backend.
    pub fn default_command(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
            // No sensible default for a custom command — the user supplies it.
            Self::Custom => "",
        }
    }

    /// Asset path of this backend's icon (resolved by the UI's asset source).
    pub fn icon(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "icons/claude.svg",
            Self::Codex => "icons/codex.svg",
            Self::Custom => "icons/custom.svg",
        }
    }

    /// Whether warren mints + passes a `--session-id`/`--name` for this backend
    /// (Claude Code only — the flags are Claude-specific).
    pub fn mints_session(&self) -> bool {
        matches!(self, Self::ClaudeCode)
    }
}

/// How a backend receives the run prompt on its command line. Built-in kinds
/// have fixed conventions; a [`AgentKind::Custom`] agent picks one explicitly.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptDelivery {
    /// Trailing positional argument: `cmd … <prompt>`.
    #[default]
    Positional,
    /// After a flag: `cmd … <flag> <prompt>` (e.g. Claude's `-p`).
    Flag(String),
    /// Piped on stdin: `printf %s <prompt> | cmd …`.
    Stdin,
    /// Not placed on the command line at all — only exported as `$WARREN_PROMPT`;
    /// the custom command references it itself.
    EnvOnly,
}

/// Launch configuration for a [`AgentKind::Custom`] agent: whether it runs as an
/// interactive (PTY-backed, resumable) session or a detached headless process,
/// and how its prompt is delivered. Ignored for built-in kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomLaunch {
    /// Run interactively in a tmux session (resumable, picker-visible) when true;
    /// otherwise spawn detached/headless (fire-and-forget, output to a run log).
    #[serde(default = "default_true")]
    pub interactive: bool,
    /// How the run prompt reaches the command.
    #[serde(default)]
    pub prompt: PromptDelivery,
}

impl Default for CustomLaunch {
    fn default() -> Self {
        Self {
            interactive: true,
            prompt: PromptDelivery::Positional,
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
    /// Launch knobs for [`AgentKind::Custom`] agents. `None` for built-in kinds,
    /// which carry their own conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomLaunch>,
}

impl Agent {
    /// The custom launch config, or its default for `Custom` agents that predate
    /// the field. Returns `None` for built-in kinds.
    pub fn custom_launch(&self) -> Option<CustomLaunch> {
        match self.kind {
            AgentKind::Custom => Some(self.custom.clone().unwrap_or_default()),
            _ => None,
        }
    }

    /// Whether this agent runs as an interactive (PTY/tmux, resumable) session.
    /// Built-in kinds are interactive; a Custom agent follows its config.
    pub fn is_interactive(&self) -> bool {
        match self.kind {
            AgentKind::ClaudeCode | AgentKind::Codex => true,
            AgentKind::Custom => self.custom_launch().map(|c| c.interactive).unwrap_or(true),
        }
    }

    /// How the run prompt is delivered for this agent, given whether the run is
    /// headless (`-p`/`exec`) or interactive (positional).
    pub fn prompt_delivery(&self, headless: bool) -> PromptDelivery {
        match self.kind {
            AgentKind::ClaudeCode => {
                if headless {
                    PromptDelivery::Flag("-p".to_string())
                } else {
                    PromptDelivery::Positional
                }
            }
            // Codex is positional in both modes; the headless subcommand (`exec`)
            // is handled separately by the runner.
            AgentKind::Codex => PromptDelivery::Positional,
            AgentKind::Custom => self.custom_launch().map(|c| c.prompt).unwrap_or_default(),
        }
    }

    /// The subcommand inserted right after the command for a headless run (Codex
    /// uses `exec`), or `None`.
    pub fn headless_subcommand(&self) -> Option<&'static str> {
        match self.kind {
            AgentKind::Codex => Some("exec"),
            _ => None,
        }
    }
}

/// An upstream MCP server warren fronts through its proxy gate
/// (`warren-mcp proxy <id>`). A **sensor** is an `McpServer` whose tools are all
/// reads; an **actuator** is the server's `wrap.approval_tools`. Warren — not the
/// upstream MCP — is the source of truth for scope + the human gate. The
/// definition lives in the **workspace `.mcp.json`** under the `warrenServers`
/// key (git-tracked, portable), not the machine-local registry. See
/// `docs/engineering/mcp-proxy.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServer {
    /// Short id; also the `.mcp.json` proxy entry name (e.g. "whatsapp").
    pub id: String,
    /// Upstream MCP launch program. Kept portable: a bare name resolved via
    /// `PATH` (e.g. "node"), or a path relative to the workspace root.
    pub command: String,
    /// Arguments passed to the upstream program. Relative paths resolve against
    /// the workspace root (the child's working directory).
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment for the upstream program (tokens, session paths, ...).
    /// Values may contain `${VAR}` references expanded from the proxy
    /// environment when loaded.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// How warren wraps this server's tools.
    #[serde(default)]
    pub wrap: WrapPolicy,
    /// Resolved workspace root used as the child's working directory when warren
    /// spawns this upstream. Populated when loaded from `.mcp.json`; never
    /// serialized (machine-local, derived).
    #[serde(skip)]
    pub cwd: Option<String>,
}

/// Which of a wrapped server's tools gate, which pass through, and the scope
/// warren enforces. Fail-closed intent: a tool the human has not classified as a
/// read should be treated as gated.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WrapPolicy {
    /// Tool names that MUST pass the human gate (outward/destructive). A call to
    /// any of these becomes an `mcp:<server>.<tool>` [`ApprovalRequest`].
    #[serde(default)]
    pub approval_tools: Vec<String>,
    /// Tools that pass through to the upstream without gating.
    #[serde(default)]
    pub read_tools: ReadTools,
    /// Fine-grained scope warren enforces (allowed chat/channel ids, JQL, ...).
    /// Generic JSON for now; precise enforcement shape is deferred (Q3a).
    #[serde(default)]
    pub scope: serde_json::Value,
}

/// Which non-gated tools pass through the proxy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadTools {
    /// Everything not listed in `approval_tools` passes through.
    #[default]
    Rest,
    /// Only these explicit tools pass through; all others are denied.
    Explicit(Vec<String>),
}

/// Scope dimensions warren can enforce, mapped to the upstream tool-argument
/// names that carry an id for that dimension. A `scope` entry keyed by the
/// dimension (e.g. `{"chats": ["x@s.whatsapp.net"]}`) constrains any tool
/// argument whose name is one of the dimension's aliases. Dimensions not listed
/// here (e.g. Jira `jql`) are advisory only — stored but not enforced; the
/// doctor flags them. See `docs/engineering/mcp-proxy.md`.
const SCOPE_DIMENSIONS: &[(&str, &[&str])] = &[
    (
        "chats",
        &["chat", "chat_id", "chat_jid", "jid", "recipient", "to"],
    ),
    ("channels", &["channel", "channel_id", "channel_jid"]),
];

/// Names of the scope dimensions warren can enforce (for docs / doctor hints).
pub fn scope_dimension_names() -> Vec<&'static str> {
    SCOPE_DIMENSIONS.iter().map(|(d, _)| *d).collect()
}

impl McpServer {
    /// Whether a tool call must pass the human gate (i.e. is an actuator).
    pub fn is_gated(&self, tool: &str) -> bool {
        self.wrap.approval_tools.iter().any(|t| t == tool)
    }

    /// Whether a tool is allowed to pass through as a read (observe) call.
    pub fn is_read(&self, tool: &str) -> bool {
        if self.is_gated(tool) {
            return false;
        }
        match &self.wrap.read_tools {
            ReadTools::Rest => true,
            ReadTools::Explicit(list) => list.iter().any(|t| t == tool),
        }
    }

    /// Enforce the wrap scope against a tool call's arguments. `gated` marks an
    /// outward (approval) tool. `Ok(())` = in scope (including when no
    /// enforceable scope is declared); `Err(reason)` = the call must be denied.
    pub fn check_scope(&self, gated: bool, args: &serde_json::Value) -> Result<(), String> {
        self.wrap.check_scope(gated, args)
    }
}

impl WrapPolicy {
    /// Whether the declared scope constrains at least one enforceable dimension.
    pub fn has_enforceable_scope(&self) -> bool {
        let Some(obj) = self.scope.as_object() else {
            return false;
        };
        SCOPE_DIMENSIONS.iter().any(|(dim, _)| {
            obj.get(*dim)
                .and_then(serde_json::Value::as_array)
                .map(|a| a.iter().any(|v| v.is_string()))
                .unwrap_or(false)
        })
    }

    /// Whether a non-empty `scope` was declared at all (even if unenforceable).
    pub fn scope_declared(&self) -> bool {
        match &self.scope {
            serde_json::Value::Object(o) => !o.is_empty(),
            serde_json::Value::Array(a) => !a.is_empty(),
            serde_json::Value::Null => false,
            _ => true,
        }
    }

    /// Core scope check. For each enforceable dimension with a non-empty
    /// allow-list, any referenced id outside the list is denied. A **gated**
    /// call that references no in-scope id for any active dimension is denied
    /// (fail-closed: a send must target an allowed conversation). A read with no
    /// referenced id is allowed (so discovery/pagination is not broken).
    pub fn check_scope(&self, gated: bool, args: &serde_json::Value) -> Result<(), String> {
        let Some(scope) = self.scope.as_object() else {
            return Ok(());
        };
        let mut any_active = false;
        let mut in_scope_hit = false;
        let mut active_dims: Vec<&str> = Vec::new();
        for (dim, aliases) in SCOPE_DIMENSIONS {
            let allowed: Vec<&str> = match scope.get(*dim).and_then(serde_json::Value::as_array) {
                Some(a) => a.iter().filter_map(serde_json::Value::as_str).collect(),
                None => continue,
            };
            if allowed.is_empty() {
                continue;
            }
            any_active = true;
            active_dims.push(dim);
            for alias in *aliases {
                let Some(v) = args.get(*alias) else { continue };
                for val in value_strings(v) {
                    if allowed.contains(&val.as_str()) {
                        in_scope_hit = true;
                    } else {
                        return Err(format!(
                            "out of scope: {dim} '{val}' is not in the allowed set"
                        ));
                    }
                }
            }
        }
        if gated && any_active && !in_scope_hit {
            return Err(format!(
                "out of scope: this gated call targets no allowed {} (scope requires an in-scope target)",
                active_dims.join("/")
            ));
        }
        Ok(())
    }
}

/// All string values a scope-relevant argument can hold: a bare string, or the
/// string elements of an array (e.g. a multi-recipient send).
fn value_strings(v: &serde_json::Value) -> Vec<String> {
    match v {
        serde_json::Value::String(s) => vec![s.clone()],
        serde_json::Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

// ---- integrations -------------------------------------------------------

/// A workspace **integration**: a bounded adapter over exactly one external
/// service, declared in `integrations/<id>/integration.toml` (the single source
/// of truth). Warren derives the `.mcp.json` `warrenServers` entry from it,
/// supervises its bridge, and health-probes it. See
/// `docs/engineering/integrations.md`.
///
/// The TOML maps table-for-table: `[integration]` → [`meta`](Self::meta),
/// `[bridge]`, `[shim]`, `[tools]`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Integration {
    #[serde(rename = "integration")]
    pub meta: IntegrationMeta,
    /// Present only for `kind = "bridge"`.
    #[serde(default)]
    pub bridge: Option<BridgeSpec>,
    /// The MCP command warren registers (the shim, for a bridge).
    pub shim: ShimSpec,
    #[serde(default)]
    pub tools: ToolsSpec,
    /// Directory the manifest was loaded from, relative to the workspace root
    /// (e.g. `integrations/whatsapp`). Derived on load; never serialized.
    #[serde(skip)]
    pub dir: Option<String>,
}

/// The `[integration]` table: identity + kind.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationMeta {
    /// Short id; matches the directory name and the derived MCP server id.
    pub id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub kind: IntegrationKind,
}

/// Whether an integration needs an always-on docker bridge or is a plain
/// per-call MCP server. See `docs/engineering/integrations.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationKind {
    /// Official, stateless-friendly API — just an MCP server warren launches
    /// per call. No docker.
    #[default]
    Direct,
    /// Stateful / unofficial — an always-on docker bridge holds the live session
    /// and a reconnect-safe shim fronts it.
    Bridge,
}

impl IntegrationKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Bridge => "bridge",
        }
    }
}

/// The `[bridge]` table: how warren supervises + probes the always-on bridge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeSpec {
    /// Compose file, relative to the integration dir.
    pub compose: String,
    /// Service/container name, for log + `docker compose ps` correlation.
    #[serde(default)]
    pub container: Option<String>,
    /// Localhost-only readiness endpoint warren GETs (`{ ok, ready, detail }`).
    pub health_url: String,
}

/// The `[shim]` table: the upstream MCP launch warren registers (and proxies).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShimSpec {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// The `[tools]` table: the proxy/approval surface warren derives a [`WrapPolicy`]
/// from.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolsSpec {
    /// Outward/destructive tools — become the wrap policy's `approval_tools`.
    #[serde(default)]
    pub approval: Vec<String>,
    /// The scope dimensions this integration's tools map to (informational; must
    /// reference [`scope_dimension_names`]). The doctor flags unknown dims.
    #[serde(default)]
    pub scope_dims: Vec<String>,
    /// Concrete scope allow-lists per dimension (`{ chats = ["…"] }`), mirrored
    /// verbatim into the derived wrap policy's `scope`.
    #[serde(default)]
    pub scope: serde_json::Value,
}

impl Integration {
    /// Derive the wrapped [`McpServer`] this integration registers — the bridge's
    /// shim (or, for a `direct` integration, the API MCP itself). `cwd` is left
    /// unset (the loader sets it to the workspace root).
    pub fn to_mcp_server(&self) -> McpServer {
        McpServer {
            id: self.meta.id.clone(),
            command: self.shim.command.clone(),
            args: self.shim.args.clone(),
            env: self.shim.env.clone(),
            wrap: WrapPolicy {
                approval_tools: self.tools.approval.clone(),
                read_tools: ReadTools::Rest,
                scope: self.tools.scope.clone(),
            },
            cwd: None,
        }
    }

    /// `scope_dims` entries warren cannot enforce (not in [`scope_dimension_names`]).
    pub fn unknown_scope_dims(&self) -> Vec<String> {
        let known = scope_dimension_names();
        self.tools
            .scope_dims
            .iter()
            .filter(|d| !known.contains(&d.as_str()))
            .cloned()
            .collect()
    }
}

/// Result of warren's two-layer health probe of an integration: container
/// liveness + application readiness. See `docs/engineering/integrations.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationHealth {
    pub id: String,
    pub kind: IntegrationKind,
    /// Container liveness (None for `direct`, or when the compose could not be
    /// inspected).
    #[serde(default)]
    pub container: Option<ContainerStatus>,
    /// App-readiness probe (None for `direct`, or when not reachable).
    #[serde(default)]
    pub app: Option<AppReadiness>,
    /// Overall verdict: is the integration working right now?
    pub healthy: bool,
    /// Human-readable summary for the CLI/UI/doctor line.
    pub detail: String,
}

/// Container liveness, distilled from `docker compose ps --format json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerStatus {
    pub running: bool,
    /// Raw compose state (e.g. "running", "restarting", "exited").
    pub state: String,
}

/// The bridge's `GET /health` response (`{ ok, ready, detail }`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppReadiness {
    /// Whether the probe reached the endpoint at all.
    pub reachable: bool,
    /// The bridge process is serving (REST up).
    #[serde(default)]
    pub ok: bool,
    /// The integration can do its job now (session paired / socket connected).
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub detail: String,
}

/// Binds a sensor adapter to a workspace, scoping exactly what it may observe.
///
/// **Deprecated** — superseded by [`McpServer`]; see `docs/engineering/mcp-proxy.md`.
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

/// A **Brief**: a read-only digest the agent posts to the workspace **Feed**.
///
/// The Feed is a third agent-output class beside [`Task`] (actionable work) and
/// [`ApprovalRequest`] (gated outward sends): a brief is something the agent
/// wants the human to *read* — a metrics recap, a dashboard summary, a digest of
/// a conversation — with no action and no gate. The agent gathers the material
/// through whatever workspace MCP read tools exist; warren only stores the brief
/// and surfaces it. Posting one is internal work (auto), never an outward send.
///
/// Durable: lives in SQLite and is git-synced as text (`state/feed.json`) so it
/// survives and syncs across devices, exactly like a [`Task`].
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

// ---- doctor (workspace health) ------------------------------------------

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_actuators_are_outward() {
        assert!(is_outward("mcp:whatsapp.send_message"));
        assert!(is_outward("mcp:discord.delete_message"));
    }

    #[test]
    fn wrap_policy_classification() {
        let s = McpServer {
            id: "whatsapp".into(),
            command: "wa-mcp".into(),
            args: vec![],
            env: BTreeMap::new(),
            wrap: WrapPolicy {
                approval_tools: vec!["send_message".into()],
                read_tools: ReadTools::Rest,
                scope: serde_json::Value::Null,
            },
            cwd: None,
        };
        assert!(s.is_gated("send_message"));
        assert!(!s.is_read("send_message"));
        assert!(s.is_read("list_messages"));
    }

    fn scoped_server(scope: serde_json::Value) -> McpServer {
        McpServer {
            id: "whatsapp".into(),
            command: "wa-mcp".into(),
            args: vec![],
            env: BTreeMap::new(),
            wrap: WrapPolicy {
                approval_tools: vec!["send_message".into()],
                read_tools: ReadTools::Rest,
                scope,
            },
            cwd: None,
        }
    }

    #[test]
    fn scope_allows_in_scope_and_denies_out_of_scope() {
        let s = scoped_server(serde_json::json!({"chats": ["x@s", "y@s"]}));
        // Gated send to an allowed chat → ok.
        assert!(s
            .check_scope(true, &serde_json::json!({"chat": "x@s", "message": "hi"}))
            .is_ok());
        // Gated send to a chat outside the set → denied.
        assert!(s
            .check_scope(true, &serde_json::json!({"chat": "z@s", "message": "hi"}))
            .is_err());
        // Read referencing an out-of-scope chat → denied.
        assert!(s
            .check_scope(false, &serde_json::json!({"chat": "z@s"}))
            .is_err());
    }

    #[test]
    fn scope_fail_closed_on_gated_without_target() {
        let s = scoped_server(serde_json::json!({"chats": ["x@s"]}));
        // Gated call with no chat arg at all → denied (must target an in-scope chat).
        assert!(s
            .check_scope(true, &serde_json::json!({"message": "hi"}))
            .is_err());
        // Read with no chat arg → allowed (discovery/pagination not broken).
        assert!(s.check_scope(false, &serde_json::json!({})).is_ok());
    }

    #[test]
    fn scope_alias_and_array_targets() {
        let s = scoped_server(serde_json::json!({"chats": ["x@s", "y@s"]}));
        // `recipient` is an alias for the chats dimension.
        assert!(s
            .check_scope(true, &serde_json::json!({"recipient": "y@s", "text": "hi"}))
            .is_ok());
        // Multi-recipient array: one out of scope → denied.
        assert!(s
            .check_scope(true, &serde_json::json!({"to": ["x@s", "z@s"]}))
            .is_err());
    }

    #[test]
    fn scope_absent_or_unenforceable_allows() {
        // No scope → always ok.
        let none = scoped_server(serde_json::Value::Null);
        assert!(none
            .check_scope(true, &serde_json::json!({"chat": "anything"}))
            .is_ok());
        assert!(!none.wrap.has_enforceable_scope());
        // Unknown dimension (jql) → advisory only, not enforced.
        let jql = scoped_server(serde_json::json!({"jql": "project = X"}));
        assert!(jql
            .check_scope(true, &serde_json::json!({"chat": "anything"}))
            .is_ok());
        assert!(!jql.wrap.has_enforceable_scope());
        assert!(jql.wrap.scope_declared());
    }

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
