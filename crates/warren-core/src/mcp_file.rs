//! The workspace `.mcp.json` as the **source of truth** for wrapped MCP servers.
//!
//! Two cooperating sections live in one file:
//!
//! - `mcpServers` — what **Claude Code** reads. Warren owns the `warren` core
//!   entry plus one `warren-mcp proxy <id>` stub per wrapped server; any other
//!   entry (e.g. a direct HTTP MCP) is left untouched. This keeps invariant 6:
//!   the agent reaches every wrapped upstream only through the warren proxy.
//! - `warrenServers` — what the **warren proxy** reads: the real upstream launch
//!   config (`command`/`args`/`env`) plus the `wrap` policy (scope, gating).
//!   Claude Code ignores this key.
//!
//! Stored values are kept portable (bare `command` resolved via `PATH`,
//! repo-relative `args`, `${VAR}` env references). On load they are resolved: env
//! is expanded and `cwd` is set to the workspace root so relative paths resolve.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};
use warren_types::{McpServer, WrapPolicy};

use crate::error::{Error, Result};

/// Top-level key holding warren's authoritative server defs.
const WARREN_KEY: &str = "warrenServers";

fn file_path(repo: &Path) -> PathBuf {
    repo.join(".mcp.json")
}

fn read_raw(repo: &Path) -> Result<Map<String, Value>> {
    let p = file_path(repo);
    if !p.exists() {
        return Ok(Map::new());
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p)?)?;
    Ok(v.as_object().cloned().unwrap_or_default())
}

fn write_raw(repo: &Path, raw: &Map<String, Value>) -> Result<()> {
    let mut s = serde_json::to_string_pretty(&Value::Object(raw.clone()))?;
    s.push('\n');
    std::fs::write(file_path(repo), s)?;
    Ok(())
}

/// Expand `${VAR}` references from the process environment. An unset var expands
/// to empty; a `${` without a closing `}` is left verbatim.
fn expand_env(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                if let Ok(v) = std::env::var(&after[..end]) {
                    out.push_str(&v);
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str("${");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Serialize a server into its `warrenServers` value: drop `id` (it is the map
/// key) and the skip-serialized `cwd`.
fn server_to_value(server: &McpServer) -> Result<Value> {
    let mut v = serde_json::to_value(server)?;
    if let Some(obj) = v.as_object_mut() {
        obj.remove("id");
    }
    Ok(v)
}

/// Load every wrapped server from `warrenServers`, **resolved** for spawning:
/// env `${VAR}` expanded and `cwd` set to the workspace root. Sorted by id.
pub fn load_servers(repo: &Path, _ws_id: &str) -> Result<Vec<McpServer>> {
    let raw = read_raw(repo)?;
    let Some(map) = raw.get(WARREN_KEY).and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (id, def) in map {
        let mut obj = def.as_object().cloned().unwrap_or_default();
        obj.insert("id".to_string(), Value::String(id.clone()));
        let mut server: McpServer = serde_json::from_value(Value::Object(obj))?;
        for val in server.env.values_mut() {
            *val = expand_env(val);
        }
        server.cwd = Some(repo.to_string_lossy().into_owned());
        out.push(server);
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Insert or replace a server's full definition, then re-derive the managed
/// `mcpServers` stubs (preserving unmanaged entries).
pub fn upsert_server(repo: &Path, ws_id: &str, server: &McpServer) -> Result<()> {
    let mut raw = read_raw(repo)?;
    let entry = raw
        .entry(WARREN_KEY.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    entry
        .as_object_mut()
        .expect("just ensured object")
        .insert(server.id.clone(), server_to_value(server)?);
    rebuild_stubs(&mut raw, ws_id);
    write_raw(repo, &raw)
}

/// Replace one server's `wrap` policy, leaving its launch config (and its
/// portable, unexpanded form) untouched.
pub fn set_wrap(repo: &Path, ws_id: &str, id: &str, wrap: &WrapPolicy) -> Result<()> {
    let mut raw = read_raw(repo)?;
    let entry = raw
        .get_mut(WARREN_KEY)
        .and_then(Value::as_object_mut)
        .and_then(|m| m.get_mut(id))
        .ok_or_else(|| Error::Invalid(format!("unknown mcp server '{id}'")))?;
    let obj = entry
        .as_object_mut()
        .ok_or_else(|| Error::Invalid(format!("mcp server '{id}' is malformed")))?;
    obj.insert("wrap".to_string(), serde_json::to_value(wrap)?);
    rebuild_stubs(&mut raw, ws_id);
    write_raw(repo, &raw)
}

/// Remove a server. Returns whether it existed.
pub fn remove_server(repo: &Path, ws_id: &str, id: &str) -> Result<bool> {
    let mut raw = read_raw(repo)?;
    let removed = raw
        .get_mut(WARREN_KEY)
        .and_then(Value::as_object_mut)
        .map(|m| m.remove(id).is_some())
        .unwrap_or(false);
    rebuild_stubs(&mut raw, ws_id);
    write_raw(repo, &raw)?;
    Ok(removed)
}

/// Rewrite only the managed `mcpServers` stubs from the current `warrenServers`.
pub fn regenerate(repo: &Path, ws_id: &str) -> Result<()> {
    let mut raw = read_raw(repo)?;
    rebuild_stubs(&mut raw, ws_id);
    write_raw(repo, &raw)
}

/// Re-derive the warren-managed `mcpServers` entries: the `warren` core server
/// plus one `warren-mcp proxy <id>` stub per `warrenServers` id. Unmanaged
/// entries (anything that is neither `warren` nor a `proxy` stub — e.g. a direct
/// HTTP MCP) are preserved untouched.
fn rebuild_stubs(raw: &mut Map<String, Value>, ws_id: &str) {
    let ids: Vec<String> = raw
        .get(WARREN_KEY)
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();

    let servers = raw
        .entry("mcpServers".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !servers.is_object() {
        *servers = Value::Object(Map::new());
    }
    let servers = servers.as_object_mut().expect("just ensured object");

    // Drop the previous warren-managed entries (core + proxy stubs); keep the rest.
    servers.retain(|k, v| {
        k != "warren" && v.pointer("/args/0").and_then(Value::as_str) != Some("proxy")
    });

    servers.insert(
        "warren".to_string(),
        json!({ "command": "warren-mcp", "env": { "WARREN_WORKSPACE": ws_id } }),
    );
    for id in ids {
        servers.insert(
            id.clone(),
            json!({
                "command": "warren-mcp",
                "args": ["proxy", id],
                "env": { "WARREN_WORKSPACE": ws_id }
            }),
        );
    }
}

#[cfg(test)]
#[path = "mcp_file_tests.rs"]
mod tests;
