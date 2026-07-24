// ---- integrations -------------------------------------------------------

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{scope_dimension_names, McpServer, ReadTools, WrapPolicy};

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
