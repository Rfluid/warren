use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use warren_types::{
    AppReadiness, ContainerStatus, Integration, IntegrationHealth, IntegrationKind,
};

use crate::error::{Error, Result};

use super::compose_path;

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
pub(super) fn container_status(output: &str, want: Option<&str>) -> ContainerStatus {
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
