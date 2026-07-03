// ========================================================================
// Global (management) mode — `WARREN_WORKSPACE` unset or `*`.
//
// A privileged control-plane surface: manage workspaces, agents, and wrapped
// MCP servers, and run any per-workspace tool by passing a `workspace` arg.
// The human gate still holds: there is NO queue_approve / queue_reject here
// either (invariant 2 is global, not per-workspace). Wire it via a `.mcp.json`
// whose `warren` server sets `WARREN_WORKSPACE` to `*`.
// ========================================================================

use serde_json::{json, Value};
use warren_core::Engine;
use warren_types::{AgentKind, McpServer, ReadTools, WrapPolicy};

use super::helpers::{custom_launch, opt_str, req_str, str_map, str_vec, to_text, tool};
use super::workspace::{call, list};

/// Tool definitions for global mode: management tools, plus every per-workspace
/// tool with an added required `workspace` argument.
pub fn list_global() -> Value {
    let mut tools = vec![
        tool(
            "workspace_list",
            "List all registered workspaces.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "workspace_show",
            "Show one workspace by id.",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "workspace_add",
            "Register + scaffold a new workspace (F1).",
            json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "path": {"type": "string", "description": "Folder to use as the workspace repo."},
                    "name": {"type": "string"},
                    "agent": {"type": "string", "description": "Agent id (defaults to the default agent)."},
                    "remote": {"type": "string", "description": "Optional git remote URL."}
                },
                "required": ["id", "path"]
            }),
        ),
        tool(
            "workspace_remove",
            "Remove a workspace from the registry (folder left on disk).",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "agent_list",
            "List registered agent backends.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "agent_add",
            "Register an agent backend.",
            json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "kind": {"type": "string", "enum": ["claudecode", "codex", "custom"], "description": "Backend kind. Default claudecode. `custom` runs an arbitrary command."},
                    "name": {"type": "string"},
                    "command": {"type": "string", "description": "Launch command (default per kind; required for custom)."},
                    "interactive": {"type": "boolean", "description": "custom only: run in an interactive tmux session (resumable) vs detached headless. Default true."},
                    "prompt": {"type": "string", "description": "custom only: how the prompt is delivered — `positional` (default), `stdin`, `env`, or `flag:<flag>` (e.g. flag:-p)."}
                },
                "required": ["id"]
            }),
        ),
        tool(
            "agent_remove",
            "Remove an agent backend (must be unused).",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "agent_default",
            "Mark an agent as the default for new workspaces.",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "mcp_add",
            "Register + wrap an upstream MCP server for a workspace (regenerates its .mcp.json).",
            json!({
                "type": "object",
                "properties": {
                    "workspace": {"type": "string"},
                    "id": {"type": "string", "description": "Server id (also the proxy entry name)."},
                    "command": {"type": "string", "description": "Upstream launch program."},
                    "args": {"type": "array", "items": {"type": "string"}},
                    "env": {"type": "object", "description": "KEY/VALUE environment for the upstream."},
                    "approval_tools": {"type": "array", "items": {"type": "string"}, "description": "Tools that must gate (fail closed)."},
                    "scope": {"type": "object", "description": "Scope warren enforces."}
                },
                "required": ["workspace", "id", "command"]
            }),
        ),
        tool(
            "mcp_list",
            "List a workspace's registered MCP servers.",
            json!({
                "type": "object", "properties": {"workspace": {"type": "string"}}, "required": ["workspace"]
            }),
        ),
        tool(
            "mcp_remove",
            "Remove a workspace's MCP server (regenerates its .mcp.json).",
            json!({
                "type": "object",
                "properties": {"workspace": {"type": "string"}, "id": {"type": "string"}},
                "required": ["workspace", "id"]
            }),
        ),
    ];
    // Every per-workspace tool, with a `workspace` arg injected.
    if let Value::Array(base) = list() {
        for mut t in base {
            inject_workspace_arg(&mut t);
            tools.push(t);
        }
    }
    Value::Array(tools)
}

/// Add a required `workspace` property to a per-workspace tool's input schema.
fn inject_workspace_arg(t: &mut Value) {
    if let Some(schema) = t.get_mut("inputSchema") {
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "workspace".to_string(),
                json!({"type": "string", "description": "Target workspace id."}),
            );
        }
        let req = schema.get_mut("required").and_then(Value::as_array_mut);
        match req {
            Some(arr) => arr.insert(0, json!("workspace")),
            None => {
                if let Some(obj) = schema.as_object_mut() {
                    obj.insert("required".to_string(), json!(["workspace"]));
                }
            }
        }
    }
}

/// Dispatch a global-mode `tools/call`. Management tools run directly; every
/// other tool reads its `workspace` arg and delegates to the per-workspace
/// [`call`] handler.
pub fn call_global(eng: &mut Engine, name: &str, args: &Value) -> Result<String, String> {
    let map = |e: warren_core::error::Error| e.to_string();
    match name {
        "workspace_list" => Ok(to_text(&eng.list_workspaces())),
        "workspace_show" => Ok(to_text(
            eng.get_workspace(req_str(args, "id")?).map_err(map)?,
        )),
        "workspace_add" => {
            let id = req_str(args, "id")?;
            let path = req_str(args, "path")?;
            let name = opt_str(args, "name").unwrap_or(id);
            let agent = opt_str(args, "agent");
            let remote = opt_str(args, "remote").map(str::to_string);
            let w = eng
                .add_workspace(id, name, path, agent, remote)
                .map_err(map)?;
            Ok(format!("added workspace '{}' at {}", w.id, w.repo_path))
        }
        "workspace_remove" => {
            eng.remove_workspace(req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "agent_list" => Ok(to_text(&eng.list_agents())),
        "agent_add" => {
            let id = req_str(args, "id")?;
            let kind = AgentKind::parse(opt_str(args, "kind").unwrap_or("claudecode"))
                .ok_or_else(|| "unknown agent kind".to_string())?;
            let custom = (kind == AgentKind::Custom).then(|| custom_launch(args));
            let a = eng
                .add_agent(
                    id,
                    opt_str(args, "name").unwrap_or(""),
                    kind,
                    opt_str(args, "command").unwrap_or(""),
                    custom,
                )
                .map_err(map)?;
            Ok(format!("added agent '{}' → {}", a.id, a.command))
        }
        "agent_remove" => {
            eng.remove_agent(req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "agent_default" => {
            eng.set_default_agent(req_str(args, "id")?).map_err(map)?;
            Ok("default set".into())
        }
        "mcp_add" => {
            let ws = req_str(args, "workspace")?;
            let server = McpServer {
                id: req_str(args, "id")?.to_string(),
                command: req_str(args, "command")?.to_string(),
                args: str_vec(args, "args"),
                env: str_map(args, "env"),
                wrap: WrapPolicy {
                    approval_tools: str_vec(args, "approval_tools"),
                    read_tools: ReadTools::Rest,
                    scope: args.get("scope").cloned().unwrap_or(Value::Null),
                },
                cwd: None,
            };
            let id = server.id.clone();
            eng.add_mcp_server(ws, server).map_err(map)?;
            Ok(format!(
                "registered mcp server '{id}' on '{ws}' (.mcp.json regenerated)"
            ))
        }
        "mcp_list" => Ok(to_text(
            &eng.list_mcp_servers(req_str(args, "workspace")?)
                .map_err(map)?,
        )),
        "mcp_remove" => {
            eng.remove_mcp_server(req_str(args, "workspace")?, req_str(args, "id")?)
                .map_err(map)?;
            Ok("removed".into())
        }
        // Everything else is a per-workspace tool: route by the `workspace` arg.
        other => {
            let ws = req_str(args, "workspace")?.to_string();
            call(eng, &ws, other, args)
        }
    }
}
