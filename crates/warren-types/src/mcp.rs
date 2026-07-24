use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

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
