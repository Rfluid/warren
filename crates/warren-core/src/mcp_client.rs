//! Minimal stdio JSON-RPC client for talking to an **upstream** MCP server.
//!
//! Used to execute an approved `mcp:<server>.<tool>` actuator: warren re-spawns
//! the upstream server, calls one tool, and closes (the proxy that queued the
//! approval is long gone — see `docs/engineering/mcp-proxy.md`). The same client
//! lists an upstream's tools for the proxy + doctor.
//!
//! Re-spawn-per-call assumes the upstream is reconnect-safe: the live session
//! (e.g. a WhatsApp bridge) lives in the docker compose, not this shim. A doctor
//! check flags servers that aren't.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

use serde_json::{json, Value};
use warren_types::McpServer;

use crate::error::{Error, Result};

/// MCP protocol version we advertise to upstream servers.
const PROTOCOL_VERSION: &str = "2024-11-05";
/// Hard cap on lines read while waiting for a response (defends against a chatty
/// or hung upstream flooding stdout).
const MAX_LINES: usize = 10_000;

/// Spawn the upstream MCP server with the configured command/args/env. The
/// working directory is the workspace root (`server.cwd`, set when the server is
/// loaded from `.mcp.json`) so repo-relative `args`/`command` resolve.
fn spawn(server: &McpServer) -> Result<Child> {
    let mut cmd = Command::new(&server.command);
    // Augment PATH before applying `server.env`: a warren daemon launched from a
    // GUI/login manager never sourced the user's shell rc, so a version-manager
    // `node`/`npx` isn't on the inherited PATH (see `crate::toolpath`). An
    // explicit PATH in `server.env` still wins, since `.envs` is applied after.
    cmd.env("PATH", crate::toolpath::augmented_path());
    cmd.args(&server.args)
        .envs(&server.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(dir) = &server.cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(|e| {
        Error::Invalid(format!(
            "could not launch mcp server '{}' (`{}`): {e}",
            server.id, server.command
        ))
    })
}

/// A live stdio session to an upstream MCP server.
struct Session {
    child: Child,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
}

impl Session {
    fn open(server: &McpServer) -> Result<Self> {
        let mut child = spawn(server)?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::Invalid("mcp server stdin unavailable".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Invalid("mcp server stdout unavailable".into()))?;
        let mut s = Session {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        };
        s.initialize()?;
        Ok(s)
    }

    /// Write one JSON-RPC message line.
    fn send(&mut self, msg: &Value) -> Result<()> {
        let mut line = serde_json::to_string(msg)?;
        line.push('\n');
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Read lines until a response with `id` arrives; return its `result` (or
    /// surface its `error`). Skips notifications / log lines.
    fn await_response(&mut self, id: i64) -> Result<Value> {
        let mut buf = String::new();
        for _ in 0..MAX_LINES {
            buf.clear();
            let n = self.stdout.read_line(&mut buf)?;
            if n == 0 {
                return Err(Error::Invalid("mcp server closed before responding".into()));
            }
            let line = buf.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(msg) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if msg.get("id").and_then(Value::as_i64) != Some(id) {
                continue; // notification or a different id
            }
            if let Some(err) = msg.get("error") {
                let m = err
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error");
                return Err(Error::Invalid(format!("mcp server error: {m}")));
            }
            return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
        }
        Err(Error::Invalid(
            "mcp server exceeded response line budget".into(),
        ))
    }

    fn initialize(&mut self) -> Result<()> {
        self.send(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "warren", "version": env!("CARGO_PKG_VERSION")}
            }
        }))?;
        self.await_response(1)?;
        // Best-effort "initialized" notification (no id, no response expected).
        let _ = self.send(&json!({
            "jsonrpc": "2.0", "method": "notifications/initialized"
        }));
        Ok(())
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Result<Value> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        self.await_response(id)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// List an upstream server's tools (the `tools` array from `tools/list`).
pub fn list_tools(server: &McpServer) -> Result<Vec<Value>> {
    let mut s = Session::open(server)?;
    let result = s.request(2, "tools/list", json!({}))?;
    Ok(result
        .get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// Call one tool on an upstream server and return its text content.
pub fn call_tool(server: &McpServer, tool: &str, args: &Value) -> Result<String> {
    let mut s = Session::open(server)?;
    let result = s.request(2, "tools/call", json!({"name": tool, "arguments": args}))?;
    if result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Err(Error::Invalid(format!(
            "tool '{tool}' returned an error: {}",
            content_text(&result)
        )));
    }
    Ok(content_text(&result))
}

/// Flatten an MCP tool result's `content` array into plain text.
fn content_text(result: &Value) -> String {
    result
        .get("content")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}
