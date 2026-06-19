//! `warren-mcp` — an MCP server that exposes one warren workspace's **safe**
//! operations to its agent over stdio.
//!
//! Two modes:
//!   - **Workspace mode** (`WARREN_WORKSPACE=<id>`): launched per workspace (the
//!     scaffold writes a `.mcp.json` pointing here), scoped to that one workspace;
//!     tools take no workspace arg. The locked, isolated surface.
//!   - **Global mode** (`WARREN_WORKSPACE` unset or `*`): a management control
//!     plane — create/manage workspaces, agents, and wrapped MCP servers, and run
//!     any per-workspace tool by passing a `workspace` arg.
//!
//! Both let the agent read state, manage tasks/schedules, and *propose* actuator
//! calls — but **neither** can approve/reject (invariant 2 is global). See
//! `tools.rs` and `manuals/mcp.md`.
//!
//! Also runs as `warren-mcp proxy <server>` (see `proxy.rs`).
//!
//! Transport: line-delimited JSON-RPC 2.0 on stdin/stdout (the MCP stdio
//! transport). stdout carries protocol messages only; everything human-facing
//! goes to stderr.

mod protocol;
mod proxy;
mod tools;

use std::io::{self, BufRead, Write};

use protocol::{Response, INVALID_PARAMS, METHOD_NOT_FOUND};
use serde_json::{json, Value};
use warren_core::Engine;

/// MCP protocol version we implement. We echo the client's requested version
/// when present (forward-compatible), else fall back to this.
const PROTOCOL_VERSION: &str = "2024-11-05";

fn main() {
    // Proxy mode: `warren-mcp proxy <server-id>` fronts one upstream MCP.
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some("proxy") {
        match argv.get(2) {
            Some(server_id) => proxy::run(server_id),
            None => {
                eprintln!("warren-mcp proxy: usage: warren-mcp proxy <server-id>");
                std::process::exit(2);
            }
        }
    }

    // `WARREN_WORKSPACE` unset or `*` → global (management) mode: manage
    // workspaces/agents/MCP servers and run any per-workspace tool by passing a
    // `workspace` arg. Otherwise: the locked per-workspace server.
    let ws_env = std::env::var("WARREN_WORKSPACE")
        .ok()
        .filter(|w| !w.trim().is_empty());
    let global = matches!(ws_env.as_deref(), None | Some("*"));

    // Open the engine (respects $WARREN_HOME). Global mode mutates it (workspace
    // management), so it's `mut`.
    let mut engine = match Engine::open_default() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("warren-mcp: cannot open warren home: {e}");
            std::process::exit(2);
        }
    };

    let ws = if global {
        eprintln!("warren-mcp: serving GLOBAL (management) surface on stdio");
        String::new()
    } else {
        // Confirm the workspace exists before serving, so a misconfiguration
        // fails loudly at launch.
        let ws = ws_env.unwrap();
        if let Err(e) = engine.get_workspace(&ws) {
            eprintln!("warren-mcp: workspace '{ws}': {e}");
            std::process::exit(2);
        }
        eprintln!("warren-mcp: serving workspace '{ws}' on stdio");
        ws
    };

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("warren-mcp: stdin read error: {e}");
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let resp = if global {
            handle_line_global(&mut engine, &line)
        } else {
            handle_line(&engine, &ws, &line)
        };
        if let Some(resp) = resp {
            let mut s = serde_json::to_string(&resp).unwrap_or_default();
            s.push('\n');
            if stdout.write_all(s.as_bytes()).is_err() || stdout.flush().is_err() {
                break;
            }
        }
    }
}

/// Dispatch one JSON-RPC line in **global (management) mode**. Mirrors
/// [`handle_line`] but advertises/dispatches the global tool surface and needs a
/// mutable engine (workspace/agent/MCP-server management). The human gate still
/// holds: no `queue_approve`/`queue_reject` here either.
fn handle_line_global(eng: &mut Engine, line: &str) -> Option<Response> {
    let req: protocol::Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("warren-mcp: bad JSON-RPC: {e}");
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
                    "serverInfo": {"name": "warren-mcp (global)", "version": env!("CARGO_PKG_VERSION")}
                }),
            )
        }
        "ping" => Response::ok(id, json!({})),
        "tools/list" => Response::ok(id, json!({"tools": tools::list_global()})),
        "tools/call" => {
            let name = req.params.get("name").and_then(Value::as_str);
            let empty = json!({});
            let args = req.params.get("arguments").unwrap_or(&empty).clone();
            match name {
                None => Response::err(id, INVALID_PARAMS, "tools/call missing 'name'"),
                Some(name) => {
                    let (text, is_error) = match tools::call_global(eng, name, &args) {
                        Ok(t) => (t, false),
                        Err(e) => (e, true),
                    };
                    Response::ok(
                        id,
                        json!({"content": [{"type": "text", "text": text}], "isError": is_error}),
                    )
                }
            }
        }
        other => Response::err(id, METHOD_NOT_FOUND, format!("unknown method '{other}'")),
    })
}

/// Parse and dispatch one JSON-RPC line. Returns `None` for notifications and
/// unparseable lines (we don't have an id to answer to).
fn handle_line(eng: &Engine, ws: &str, line: &str) -> Option<Response> {
    let req: protocol::Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("warren-mcp: bad JSON-RPC: {e}");
            return None;
        }
    };
    // Notifications (no id) get no response.
    let id = req.id.clone()?;

    Some(match req.method.as_str() {
        "initialize" => {
            // Echo the client's requested protocol version when valid.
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
                    "serverInfo": {"name": "warren-mcp", "version": env!("CARGO_PKG_VERSION")}
                }),
            )
        }
        "ping" => Response::ok(id, json!({})),
        "tools/list" => Response::ok(id, json!({"tools": tools::list()})),
        "tools/call" => {
            let name = req.params.get("name").and_then(Value::as_str);
            let empty = json!({});
            let args = req.params.get("arguments").unwrap_or(&empty);
            match name {
                None => Response::err(id, INVALID_PARAMS, "tools/call missing 'name'"),
                Some(name) => {
                    let (text, is_error) = match tools::call(eng, ws, name, args) {
                        Ok(t) => (t, false),
                        Err(e) => (e, true),
                    };
                    Response::ok(
                        id,
                        json!({
                            "content": [{"type": "text", "text": text}],
                            "isError": is_error
                        }),
                    )
                }
            }
        }
        other => Response::err(id, METHOD_NOT_FOUND, format!("unknown method '{other}'")),
    })
}
