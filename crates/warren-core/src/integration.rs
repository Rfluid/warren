//! Integrations — the contract layer over `integrations/<id>/integration.toml`.
//!
//! An integration is a bounded adapter over one external service (see
//! `docs/engineering/integrations.md`). The manifest is the **single source of
//! truth**: warren derives the `.mcp.json` `warrenServers` entry from it
//! ([`derive_servers`] / [`sync_mcp`]), supervises its bridge via [`crate::docker`],
//! and answers "is it working right now?" with a two-layer health probe
//! ([`health`]): container liveness + an application-readiness GET.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use warren_types::{
    AppReadiness, ContainerStatus, Integration, IntegrationHealth, IntegrationKind, McpServer,
};

use crate::error::{Error, Result};

/// Directory under the workspace root that holds integration folders.
const DIR: &str = "integrations";
const MANIFEST: &str = "integration.toml";

/// Discover every integration in a workspace by globbing
/// `integrations/*/integration.toml`. Sorted by id. A manifest that fails to
/// parse is an error (a malformed contract should be loud, not silently skipped).
pub fn discover(repo: &Path) -> Result<Vec<Integration>> {
    let root = repo.join(DIR);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest = path.join(MANIFEST);
        if !manifest.exists() {
            continue;
        }
        out.push(parse(&manifest, repo)?);
    }
    out.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    Ok(out)
}

/// Load one integration by id. Errors if it has no manifest.
pub fn load(repo: &Path, id: &str) -> Result<Integration> {
    let manifest = repo.join(DIR).join(id).join(MANIFEST);
    if !manifest.exists() {
        return Err(Error::Invalid(format!("unknown integration '{id}'")));
    }
    parse(&manifest, repo)
}

/// Parse a manifest, validate it, and record its dir relative to the repo.
fn parse(manifest: &Path, repo: &Path) -> Result<Integration> {
    let text = std::fs::read_to_string(manifest)?;
    let mut integ: Integration = toml::from_str(&text)
        .map_err(|e| Error::Invalid(format!("{}: {e}", manifest.display())))?;
    // Store the relative dir with forward slashes so the recorded value is
    // identical across platforms (Windows would otherwise yield backslashes).
    // `Path::join` accepts forward slashes on Windows, so consumers are unaffected.
    let dir = manifest
        .parent()
        .and_then(|p| p.strip_prefix(repo).ok())
        .map(|p| p.to_string_lossy().replace('\\', "/"));
    integ.dir = dir;
    validate(&integ)?;
    Ok(integ)
}

/// Enforce the manifest's internal consistency (the doctor reports this too, but
/// loading should also fail closed on a contradictory contract).
fn validate(i: &Integration) -> Result<()> {
    let id = &i.meta.id;
    if id.is_empty() {
        return Err(Error::Invalid("integration id is empty".into()));
    }
    if i.shim.command.is_empty() {
        return Err(Error::Invalid(format!("'{id}': [shim] command is empty")));
    }
    match i.meta.kind {
        IntegrationKind::Bridge => {
            let Some(b) = &i.bridge else {
                return Err(Error::Invalid(format!(
                    "'{id}': kind=bridge requires a [bridge] table"
                )));
            };
            if !b.health_url.starts_with("http://127.0.0.1")
                && !b.health_url.starts_with("http://localhost")
            {
                return Err(Error::Invalid(format!(
                    "'{id}': bridge.health_url must bind localhost (got '{}')",
                    b.health_url
                )));
            }
        }
        IntegrationKind::Direct => {
            if i.bridge.is_some() {
                return Err(Error::Invalid(format!(
                    "'{id}': kind=direct must not declare a [bridge] table"
                )));
            }
        }
    }
    Ok(())
}

/// The compose file for a bridge, resolved against the repo (workspace root).
pub fn compose_path(repo: &Path, i: &Integration) -> Option<PathBuf> {
    let (dir, bridge) = (i.dir.as_ref()?, i.bridge.as_ref()?);
    Some(repo.join(dir).join(&bridge.compose))
}

// ---- lifecycle ----------------------------------------------------------

/// Bring an integration up: `docker compose up -d` for a bridge; a no-op for a
/// `direct` integration (warren launches its MCP per call, nothing to supervise).
pub fn up(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::up(&p),
        None => Ok(()),
    }
}

pub fn down(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::down(&p),
        None => Ok(()),
    }
}

pub fn restart(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::restart(&p),
        None => Ok(()),
    }
}

/// Suspend a bridge without tearing it down: `docker compose stop` halts the
/// container but keeps it (and its live session), so [`start`] can resume it
/// cheaply. The soft counterpart to [`down`] (which removes the container). A
/// no-op for a `direct` integration.
pub fn stop(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::stop(&p),
        None => Ok(()),
    }
}

/// Resume a `stop`ped bridge: `docker compose start`. The soft counterpart to
/// [`up`] — no recreate and no `.mcp.json` re-derive, since the container (and
/// its wiring) already exist. A no-op for a `direct` integration.
pub fn start(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::start(&p),
        None => Ok(()),
    }
}

// ---- health -------------------------------------------------------------

/// Two-layer health: container liveness (`docker compose ps`) + application
/// readiness (`GET health_url`). Never errors — an unreachable bridge or stopped
/// container is a *degraded* verdict, not a failure to compute one.
pub fn health(repo: &Path, i: &Integration) -> IntegrationHealth {
    let id = i.meta.id.clone();
    if i.meta.kind == IntegrationKind::Direct {
        return IntegrationHealth {
            id,
            kind: i.meta.kind,
            container: None,
            app: None,
            healthy: true,
            detail: "direct MCP (per-call; nothing to supervise)".into(),
        };
    }

    let container = compose_path(repo, i).and_then(|p| {
        crate::docker::status(&p).ok().map(|out| {
            container_status(&out, i.bridge.as_ref().and_then(|b| b.container.as_deref()))
        })
    });

    let app = i
        .bridge
        .as_ref()
        .map(|b| probe(&b.health_url, Duration::from_secs(3)));

    let running = container.as_ref().map(|c| c.running).unwrap_or(false);
    let ready = app
        .as_ref()
        .map(|a| a.reachable && a.ok && a.ready)
        .unwrap_or(false);
    let healthy = running && ready;

    let detail = if healthy {
        app.as_ref()
            .map(|a| {
                if a.detail.is_empty() {
                    "up + ready".to_string()
                } else {
                    a.detail.clone()
                }
            })
            .unwrap_or_else(|| "up + ready".into())
    } else if !running {
        match &container {
            Some(c) => format!("container not running (state: {})", c.state),
            None => "container not found (run `warren integration up`)".into(),
        }
    } else {
        match &app {
            Some(a) if !a.reachable => "container up but /health unreachable".into(),
            Some(a) if !a.ok => "container up but bridge reports not ok".into(),
            Some(a) if !a.ready => format!(
                "container up but not ready{}",
                if a.detail.is_empty() {
                    String::new()
                } else {
                    format!(": {}", a.detail)
                }
            ),
            _ => "degraded".into(),
        }
    };

    IntegrationHealth {
        id,
        kind: i.meta.kind,
        container,
        app,
        healthy,
        detail,
    }
}

/// Distil `docker compose ps --format json` into the bridge service's liveness.
/// Compose emits either a JSON array or newline-delimited objects depending on
/// version; handle both. Match the named container when given, else the first
/// service.
fn container_status(output: &str, want: Option<&str>) -> ContainerStatus {
    let mut services: Vec<serde_json::Value> = Vec::new();
    let trimmed = output.trim();
    if let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(trimmed) {
        services = arr;
    } else {
        for line in trimmed.lines().filter(|l| !l.trim().is_empty()) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                services.push(v);
            }
        }
    }
    let pick = services.iter().find(|s| match want {
        Some(name) => {
            s.get("Name").and_then(|v| v.as_str()) == Some(name)
                || s.get("Service").and_then(|v| v.as_str()) == Some(name)
        }
        None => true,
    });
    match pick {
        Some(s) => {
            let state = s
                .get("State")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            ContainerStatus {
                running: state.eq_ignore_ascii_case("running"),
                state,
            }
        }
        None => ContainerStatus {
            running: false,
            state: "absent".into(),
        },
    }
}

/// Probe a bridge's `GET /health`, expecting `{ ok, ready, detail }`. Localhost
/// only, short timeout, no TLS — a hand-rolled HTTP/1.0 GET keeps warren
/// dependency-light (no async HTTP client). Any transport error → unreachable.
fn probe(url: &str, timeout: Duration) -> AppReadiness {
    match http_get_json(url, timeout) {
        Ok(v) => AppReadiness {
            reachable: true,
            ok: v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false),
            // `ready` is the contract field; accept the legacy `connected` alias
            // so a not-yet-migrated bridge image still reports honestly.
            ready: v
                .get("ready")
                .or_else(|| v.get("connected"))
                .and_then(|x| x.as_bool())
                .unwrap_or(false),
            detail: v
                .get("detail")
                .or_else(|| v.get("user"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        },
        Err(_) => AppReadiness {
            reachable: false,
            ..Default::default()
        },
    }
}

/// Minimal blocking HTTP/1.0 GET for a localhost URL; returns the parsed JSON
/// body. HTTP/1.0 means the server closes the connection after the response, so
/// "read to EOF" is an unambiguous body delimiter.
fn http_get_json(url: &str, timeout: Duration) -> Result<serde_json::Value> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| Error::Invalid(format!("health_url must be http://: {url}")))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let host_port = if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    let addr = host_port
        .to_socket_addrs()
        .map_err(|e| Error::Invalid(format!("resolve {host_port}: {e}")))?
        .next()
        .ok_or_else(|| Error::Invalid(format!("no address for {host_port}")))?;

    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| Error::Docker(format!("connect {host_port}: {e}")))?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();
    let req = format!(
        "GET {path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\nAccept: application/json\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| Error::Docker(format!("write request: {e}")))?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| Error::Docker(format!("read response: {e}")))?;
    let text = String::from_utf8_lossy(&raw);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or(&text)
        .trim();
    serde_json::from_str(body).map_err(Error::from)
}

// ---- derivation: manifest -> .mcp.json ----------------------------------

/// The wrapped [`McpServer`] this integration derives (its proxy + wrap policy).
pub fn derive_server(i: &Integration) -> McpServer {
    i.to_mcp_server()
}

/// Whether the on-disk `.mcp.json` `warrenServers.<id>` matches what the manifest
/// derives. Compares the portable launch + wrap surface (ignoring the resolved,
/// machine-local `cwd`). `None` for `current` means the entry is missing.
pub fn drifts(i: &Integration, current: Option<&McpServer>) -> bool {
    let want = derive_server(i);
    match current {
        None => true,
        Some(got) => {
            want.command != got.command
                || want.args != got.args
                || want.env != got.env
                || want.wrap.approval_tools != got.wrap.approval_tools
                || want.wrap.scope != got.wrap.scope
        }
    }
}

/// Regenerate the workspace `.mcp.json` `warrenServers` from every integration
/// manifest (the manifest wins). Returns the ids that were (re)written.
pub fn sync_mcp(repo: &Path, ws_id: &str) -> Result<Vec<String>> {
    let integrations = discover(repo)?;
    let mut ids = Vec::new();
    for i in &integrations {
        crate::mcp_file::upsert_server(repo, ws_id, &derive_server(i))?;
        ids.push(i.meta.id.clone());
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_manifest(repo: &Path, id: &str, body: &str) {
        let dir = repo.join(DIR).join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), body).unwrap();
    }

    const WHATSAPP: &str = r#"
[integration]
id = "whatsapp"
display_name = "WhatsApp"
kind = "bridge"

[bridge]
compose = "docker-compose.yml"
container = "vendeai-whatsapp-bridge"
health_url = "http://127.0.0.1:8080/health"

[shim]
command = "node"
args = ["integrations/whatsapp/shim/index.js"]
env = { BRIDGE_URL = "http://localhost:8080" }

[tools]
approval = ["send_message"]
scope_dims = ["chats"]
scope = { chats = ["a@s.whatsapp.net"] }
"#;

    #[test]
    fn discover_parses_and_sets_dir() {
        let dir = tempdir().unwrap();
        write_manifest(dir.path(), "whatsapp", WHATSAPP);
        let found = discover(dir.path()).unwrap();
        assert_eq!(found.len(), 1);
        let i = &found[0];
        assert_eq!(i.meta.id, "whatsapp");
        assert_eq!(i.meta.kind, IntegrationKind::Bridge);
        assert_eq!(i.dir.as_deref(), Some("integrations/whatsapp"));
        assert_eq!(
            compose_path(dir.path(), i).unwrap(),
            dir.path().join("integrations/whatsapp/docker-compose.yml")
        );
    }

    #[test]
    fn derives_mcp_server_surface() {
        let dir = tempdir().unwrap();
        write_manifest(dir.path(), "whatsapp", WHATSAPP);
        let i = load(dir.path(), "whatsapp").unwrap();
        let s = derive_server(&i);
        assert_eq!(s.id, "whatsapp");
        assert_eq!(s.command, "node");
        assert_eq!(s.wrap.approval_tools, vec!["send_message".to_string()]);
        assert_eq!(s.wrap.scope["chats"][0], "a@s.whatsapp.net");
        // A freshly derived server with no .mcp.json entry yet drifts.
        assert!(drifts(&i, None));
        assert!(!drifts(&i, Some(&derive_server(&i))));
    }

    #[test]
    fn bridge_requires_localhost_health_url() {
        let dir = tempdir().unwrap();
        write_manifest(
            dir.path(),
            "bad",
            r#"
[integration]
id = "bad"
kind = "bridge"
[bridge]
compose = "docker-compose.yml"
health_url = "http://10.0.0.5:8080/health"
[shim]
command = "node"
"#,
        );
        assert!(load(dir.path(), "bad").is_err());
    }

    #[test]
    fn sync_writes_warrenservers() {
        let dir = tempdir().unwrap();
        write_manifest(dir.path(), "whatsapp", WHATSAPP);
        let ids = sync_mcp(dir.path(), "ws").unwrap();
        assert_eq!(ids, vec!["whatsapp".to_string()]);
        let loaded = crate::mcp_file::load_servers(dir.path(), "ws").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].command, "node");
        assert!(!drifts(
            &load(dir.path(), "whatsapp").unwrap(),
            Some(&loaded[0])
        ));
    }

    #[test]
    fn container_status_parses_ndjson_and_array() {
        let nd =
            r#"{"Name":"vendeai-whatsapp-bridge","Service":"whatsapp-bridge","State":"running"}"#;
        let cs = container_status(nd, Some("vendeai-whatsapp-bridge"));
        assert!(cs.running);
        let arr = r#"[{"Name":"x","State":"exited"}]"#;
        assert!(!container_status(arr, None).running);
        assert_eq!(container_status("", None).state, "absent");
    }
}
