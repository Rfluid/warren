//! Proxy mode: `warren-mcp proxy <server-id>`.
//!
//! Fronts one upstream comms MCP so the agent reaches it **only through warren**.
//! Read tools pass through (scoped); tools in the server's `approval_tools` do
//! NOT forward — they become `mcp:<server>.<tool>` approvals the human decides.
//! On approve, warren-core re-spawns the upstream and makes the real call. See
//! `docs/engineering/mcp-proxy.md`.

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};
use warren_core::approval::{Proposal, Proposed};
use warren_core::{mcp_client, Engine};
use warren_types::McpServer;

use crate::protocol::{Request, Response, INVALID_PARAMS, METHOD_NOT_FOUND};

const PROTOCOL_VERSION: &str = "2024-11-05";
/// Args a human-editable draft is extracted from for a gated send (first match).
const DRAFT_KEYS: &[&str] = &["message", "body", "text", "content"];

/// Run the proxy event loop for `server_id` in `$WARREN_WORKSPACE`.
pub fn run(server_id: &str) -> ! {
    let ws = match std::env::var("WARREN_WORKSPACE") {
        Ok(w) if !w.trim().is_empty() => w,
        _ => {
            eprintln!("warren-mcp proxy: WARREN_WORKSPACE is required");
            std::process::exit(2);
        }
    };
    let engine = match Engine::open_default() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("warren-mcp proxy: cannot open warren home: {e}");
            std::process::exit(2);
        }
    };
    let server = match engine.mcp_server(&ws, server_id) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("warren-mcp proxy: server '{server_id}' in '{ws}': {e}");
            std::process::exit(2);
        }
    };
    eprintln!("warren-mcp proxy: fronting '{server_id}' for workspace '{ws}' on stdio");

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("warren-mcp proxy: stdin read error: {e}");
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle(&engine, &ws, &server, &line) {
            let mut s = serde_json::to_string(&resp).unwrap_or_default();
            s.push('\n');
            if stdout.write_all(s.as_bytes()).is_err() || stdout.flush().is_err() {
                break;
            }
        }
    }
    std::process::exit(0);
}

fn handle(eng: &Engine, ws: &str, server: &McpServer, line: &str) -> Option<Response> {
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("warren-mcp proxy: bad JSON-RPC: {e}");
            return None;
        }
    };
    let id = req.id.clone()?;

    Some(match req.method.as_str() {
        "initialize" => {
            let version = req
                .params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOL_VERSION)
                .to_string();
            Response::ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {
                        "name": format!("warren-proxy:{}", server.id),
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )
        }
        "ping" => Response::ok(id, json!({})),
        "tools/list" => match mcp_client::list_tools(server) {
            Ok(tools) => {
                // Pass tools through; drop any the scope/read policy denies (and
                // that aren't gated — gated tools must stay visible so the agent
                // can propose them).
                let visible: Vec<Value> = tools
                    .into_iter()
                    .filter(|t| {
                        let name = t.get("name").and_then(Value::as_str).unwrap_or("");
                        server.is_gated(name) || server.is_read(name)
                    })
                    .collect();
                Response::ok(id, json!({ "tools": visible }))
            }
            Err(e) => {
                eprintln!("warren-mcp proxy: upstream tools/list failed: {e}");
                Response::ok(id, json!({ "tools": [] }))
            }
        },
        "tools/call" => {
            let name = match req.params.get("name").and_then(Value::as_str) {
                Some(n) => n.to_string(),
                None => {
                    return Some(Response::err(
                        id,
                        INVALID_PARAMS,
                        "tools/call missing 'name'",
                    ))
                }
            };
            let empty = json!({});
            let args = req.params.get("arguments").unwrap_or(&empty).clone();
            let (text, is_error) = call_tool(eng, ws, server, &name, args);
            Response::ok(
                id,
                json!({"content": [{"type": "text", "text": text}], "isError": is_error}),
            )
        }
        other => Response::err(id, METHOD_NOT_FOUND, format!("unknown method '{other}'")),
    })
}

/// Mediate one tool call: scope-check first, then gated → approval; read →
/// forward; otherwise deny.
fn call_tool(
    eng: &Engine,
    ws: &str,
    server: &McpServer,
    tool: &str,
    args: Value,
) -> (String, bool) {
    let gated = server.is_gated(tool);
    let read = !gated && server.is_read(tool);
    // Enforce the wrap scope before touching the upstream or the gate. Warren —
    // not the upstream MCP — is the source of truth for scope (mcp-proxy.md Q3a).
    if gated || read {
        if let Err(reason) = server.check_scope(gated, &args) {
            return (
                json!({"outcome": "denied", "tool": tool, "reason": reason}).to_string(),
                true,
            );
        }
    }
    if gated {
        let actuator = format!("mcp:{}.{}", server.id, tool);
        let mut p = Proposal::new(actuator, args.clone()).source("agent:mcp");
        if let Some(d) = extract_draft(&args) {
            p = p.draft(d);
        }
        return match eng.propose(ws, p) {
            Ok(Proposed::Pending(r)) => (
                json!({
                    "outcome": "pending",
                    "id": r.id,
                    "tool": tool,
                    "note": "queued for human approval — warren will run it on approve; you cannot approve it yourself"
                })
                .to_string(),
                false,
            ),
            Ok(Proposed::Executed { result, .. }) => {
                (json!({"outcome": "executed", "result": result}).to_string(), false)
            }
            Ok(Proposed::Forbidden(_)) => {
                (json!({"outcome": "forbidden", "tool": tool}).to_string(), false)
            }
            Err(e) => (format!("propose failed: {e}"), true),
        };
    }
    if read {
        return match mcp_client::call_tool(server, tool, &args) {
            Ok(text) => (text, false),
            Err(e) => (format!("upstream call failed: {e}"), true),
        };
    }
    (
        format!("tool '{tool}' is not permitted by this server's scope"),
        true,
    )
}

fn extract_draft(args: &Value) -> Option<String> {
    let obj = args.as_object()?;
    for k in DRAFT_KEYS {
        if let Some(v) = obj.get(*k).and_then(Value::as_str) {
            return Some(v.to_string());
        }
    }
    None
}
