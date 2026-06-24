//! Workspace doctor — "is this a well-formed warren workspace?"
//!
//! Each [`DoctorCheck`] reports a status + how to resolve it: a deterministic fix
//! warren can apply ([`fix`]), or a ready agent prompt the human pastes to the
//! workspace agent (which runs `doctor_fix` over MCP). Every workspace-setup
//! feature must add a check here (conventions invariant 7). See
//! `docs/engineering/doctor.md`.

use std::path::Path;

use serde_json::Value;
use warren_types::{CheckStatus, DoctorCheck, DoctorReport, Fix, Severity, Workspace};

use crate::error::{Error, Result};
use crate::registry::Registry;

/// Run every check against a workspace.
pub fn run(reg: &Registry, ws_id: &str) -> Result<DoctorReport> {
    let ws = reg.get(ws_id)?;
    let repo = Path::new(&ws.repo_path);
    let mut checks = vec![
        check_entrypoints(repo),
        check_gitignore(repo),
        check_state_dir(repo),
        check_recall_index(repo),
    ];
    let mcp = read_mcp_json(repo);
    checks.push(check_warren_entry(ws, &mcp));
    checks.push(check_proxy_entries(ws, &mcp));
    if let Some(c) = check_direct_servers(&mcp) {
        checks.push(c);
    }
    checks.extend(check_unwrapped_outward(ws));
    checks.extend(check_scope(ws));
    checks.extend(check_upstream_on_path(ws));
    checks.extend(check_integrations(ws, repo));
    Ok(DoctorReport {
        workspace: ws_id.to_string(),
        checks,
    })
}

/// Apply a deterministic fix by check id. Errors for non-deterministic checks.
pub fn fix(reg: &Registry, ws_id: &str, check_id: &str) -> Result<String> {
    let ws = reg.get(ws_id)?;
    let repo = Path::new(&ws.repo_path);
    match check_id {
        "contract.entrypoints" => {
            let mut made = Vec::new();
            for (name, body) in entrypoint_defaults(ws) {
                let p = repo.join(&name);
                if !p.exists() {
                    std::fs::write(&p, body)?;
                    made.push(name);
                }
            }
            Ok(if made.is_empty() {
                "entrypoints already present".into()
            } else {
                format!("created {}", made.join(", "))
            })
        }
        "git.ignore-secrets" => {
            let path = repo.join(".gitignore");
            let mut content = std::fs::read_to_string(&path).unwrap_or_default();
            let mut added = Vec::new();
            for line in [".warren/", "credentials/"] {
                if !content.lines().any(|l| l.trim() == line) {
                    if !content.is_empty() && !content.ends_with('\n') {
                        content.push('\n');
                    }
                    content.push_str(line);
                    content.push('\n');
                    added.push(line);
                }
            }
            std::fs::write(&path, content)?;
            Ok(if added.is_empty() {
                ".gitignore already covers secrets".into()
            } else {
                format!("added to .gitignore: {}", added.join(", "))
            })
        }
        "store.state-dir" => {
            std::fs::create_dir_all(repo.join("state"))?;
            Ok("created state/".into())
        }
        "memory.recall-index" => {
            let n = crate::memory::MemoryIndex::open(repo)?.rebuild()?;
            Ok(format!("rebuilt recall index ({n} memory docs)"))
        }
        "mcp.warren-entry" | "mcp.proxy-entries-match-registry" => {
            reg.regenerate_mcp_json(ws_id)?;
            Ok("regenerated .mcp.json from the registry".into())
        }
        id if id.starts_with("integration.derived-mcp") => {
            let ids = crate::integration::sync_mcp(repo, ws_id)?;
            Ok(format!(
                "regenerated .mcp.json warrenServers from manifests: {}",
                ids.join(", ")
            ))
        }
        other => Err(Error::Invalid(format!(
            "check '{other}' has no deterministic fix (resolve via the agent prompt)"
        ))),
    }
}

// ---- individual checks --------------------------------------------------

fn check_entrypoints(repo: &Path) -> DoctorCheck {
    let missing: Vec<&str> = ["AGENTS.md", "AGENT.md", "CLAUDE.md"]
        .into_iter()
        .filter(|f| !repo.join(f).exists())
        .collect();
    mk(
        "contract.entrypoints",
        "Agent entrypoints present (AGENTS.md / AGENT.md / CLAUDE.md)",
        Severity::Warn,
        missing.is_empty(),
        if missing.is_empty() {
            "all present".into()
        } else {
            format!("missing: {}", missing.join(", "))
        },
        Fix::Deterministic,
    )
}

fn check_gitignore(repo: &Path) -> DoctorCheck {
    let content = std::fs::read_to_string(repo.join(".gitignore")).unwrap_or_default();
    let missing: Vec<&str> = [".warren/", "credentials/"]
        .into_iter()
        .filter(|l| !content.lines().any(|x| x.trim() == *l))
        .collect();
    mk(
        "git.ignore-secrets",
        "Secrets + working state gitignored (.warren/, credentials/)",
        Severity::Error,
        missing.is_empty(),
        if missing.is_empty() {
            "covered".into()
        } else {
            format!("missing .gitignore entries: {}", missing.join(", "))
        },
        Fix::Deterministic,
    )
}

fn check_state_dir(repo: &Path) -> DoctorCheck {
    let ok = repo.join("state").is_dir();
    mk(
        "store.state-dir",
        "Durable text-state dir exists (state/)",
        Severity::Warn,
        ok,
        if ok {
            "present".into()
        } else {
            "state/ is missing (durable export target)".into()
        },
        Fix::Deterministic,
    )
}

/// The memory recall index (FTS5 over `.agent/memory/**`) should mirror the MD on
/// disk. Stale or missing → the agent's `memory_search` recall is incomplete. The
/// deterministic fix rebuilds it from the MD (the source of truth). Read-only: never
/// creates the index db just to check it.
fn check_recall_index(repo: &Path) -> DoctorCheck {
    use crate::memory::MemoryIndex;
    let disk =
        crate::memory::disk_stats(repo).unwrap_or(crate::memory::IndexStats { docs: 0, chars: 0 });
    let db_present = MemoryIndex::db_path(repo).exists();
    let (ok, detail) = if !db_present {
        if disk.docs == 0 {
            (
                true,
                "no memory yet; index will build on first write".into(),
            )
        } else {
            (
                false,
                format!("recall index missing ({} memory docs unindexed)", disk.docs),
            )
        }
    } else {
        match MemoryIndex::open(repo).and_then(|i| i.indexed_stats()) {
            Ok(idx) if idx == disk => (true, format!("index fresh ({} docs)", idx.docs)),
            Ok(idx) => (
                false,
                format!(
                    "recall index stale (indexed {} docs / {} chars, disk has {} / {})",
                    idx.docs, idx.chars, disk.docs, disk.chars
                ),
            ),
            Err(e) => (false, format!("recall index unreadable: {e}")),
        }
    };
    mk(
        "memory.recall-index",
        "Memory recall index mirrors the MD memory (.warren/index/)",
        Severity::Warn,
        ok,
        detail,
        Fix::Deterministic,
    )
}

fn check_warren_entry(ws: &Workspace, mcp: &Option<Value>) -> DoctorCheck {
    let ok = mcp
        .as_ref()
        .and_then(|m| m.pointer("/mcpServers/warren/env/WARREN_WORKSPACE"))
        .and_then(Value::as_str)
        == Some(ws.id.as_str());
    mk(
        "mcp.warren-entry",
        "`.mcp.json` wires the warren server with the right workspace",
        Severity::Error,
        ok,
        if ok {
            "warren entry correct".into()
        } else {
            "missing/incorrect `warren` server entry (WARREN_WORKSPACE mismatch)".into()
        },
        Fix::Deterministic,
    )
}

fn check_proxy_entries(ws: &Workspace, mcp: &Option<Value>) -> DoctorCheck {
    let servers = mcp
        .as_ref()
        .and_then(|m| m.get("mcpServers"))
        .and_then(Value::as_object);
    let mut problems = Vec::new();
    match servers {
        None => {
            if !ws.mcp_servers.is_empty() {
                problems.push("`.mcp.json` has no mcpServers".to_string());
            }
        }
        Some(map) => {
            // Every warren-wrapped server must be reached through its proxy stub.
            for s in &ws.mcp_servers {
                match map.get(&s.id) {
                    None => problems.push(format!("'{}' registered but not in .mcp.json", s.id)),
                    Some(entry) => {
                        let proxied =
                            entry.pointer("/args/0").and_then(Value::as_str) == Some("proxy");
                        if !proxied {
                            problems.push(format!("'{}' entry does not use `proxy` mode", s.id));
                        }
                    }
                }
            }
        }
    }
    mk(
        "mcp.proxy-entries-match-registry",
        "Warren-wrapped MCPs are reached through the proxy",
        Severity::Error,
        problems.is_empty(),
        if problems.is_empty() {
            "all wrapped servers proxied".into()
        } else {
            problems.join("; ")
        },
        Fix::Deterministic,
    )
}

/// Direct (non-warren) MCP servers are **allowed**: the human may wire an MCP the
/// agent reaches without warren's proxy (e.g. a read-only HTTP service like
/// Sentry). Such servers bypass warren's gate + scope by design, so surface them
/// as an informational note — never a failure. Returns `None` when there are none.
fn check_direct_servers(mcp: &Option<Value>) -> Option<DoctorCheck> {
    let map = mcp
        .as_ref()
        .and_then(|m| m.get("mcpServers"))
        .and_then(Value::as_object)?;
    let mut direct: Vec<&str> = map
        .iter()
        .filter(|(k, v)| {
            k.as_str() != "warren" && v.pointer("/args/0").and_then(Value::as_str) != Some("proxy")
        })
        .map(|(k, _)| k.as_str())
        .collect();
    if direct.is_empty() {
        return None;
    }
    direct.sort_unstable();
    Some(mk(
        "mcp.direct-servers",
        "Direct (non-warren) MCP servers",
        Severity::Info,
        true,
        format!(
            "reachable by the agent without warren's proxy — gate + scope do not apply: {}. \
             Intended for read-only/external MCPs; wrap any that can send/edit.",
            direct.join(", ")
        ),
        Fix::None,
    ))
}

fn check_unwrapped_outward(ws: &Workspace) -> Vec<DoctorCheck> {
    let mut out = Vec::new();
    for s in &ws.mcp_servers {
        let ungated = s.wrap.approval_tools.is_empty();
        if ungated {
            out.push(mk(
                &format!("mcp.no-unwrapped-outward.{}", s.id),
                &format!("Server '{}' has classified outward tools", s.id),
                Severity::Warn,
                false,
                format!(
                    "'{}' has no approval_tools — every tool passes through ungated. \
                     Classify its outward (send/edit/delete) tools.",
                    s.id
                ),
                Fix::AgentPrompt(format!(
                    "Use the warren MCP tools to inspect server '{srv}' and classify its tools. \
                     List '{srv}'s tools, decide which act outward (send/reply/edit/delete/transition), \
                     and set them as approval_tools so they pass the human gate. Then run doctor_check \
                     to confirm `mcp.no-unwrapped-outward.{srv}` is resolved.",
                    srv = s.id
                )),
            ));
        }
    }
    out
}

/// Each wrapped server should restrict its conversations through an enforceable
/// scope. Gated servers with no enforceable scope send to *any* conversation
/// (gate-only, no scope limit); declared-but-unenforceable scope is advisory and
/// silently does nothing. Both are warns the human should resolve.
fn check_scope(ws: &Workspace) -> Vec<DoctorCheck> {
    let dims = warren_types::scope_dimension_names().join(", ");
    let mut out = Vec::new();
    for s in &ws.mcp_servers {
        let enforceable = s.wrap.has_enforceable_scope();
        let declared = s.wrap.scope_declared();
        let has_gated = !s.wrap.approval_tools.is_empty();
        let (ok, detail, fix) = if enforceable {
            (true, format!("scope enforced for '{}'", s.id), Fix::None)
        } else if declared {
            (
                false,
                format!(
                    "'{}' declares a scope warren cannot enforce — it is advisory only. \
                     Enforceable dimensions: {dims}.",
                    s.id
                ),
                Fix::AgentPrompt(format!(
                    "Server '{srv}' has a scope warren can't enforce. Re-express it using an \
                     enforceable dimension ({dims}) — e.g. {{\"chats\": [\"<allowed-id>\"]}} — so \
                     warren restricts which conversations the agent can reach and send to. Then \
                     run doctor_check to confirm `mcp.scope.{srv}` is resolved.",
                    srv = s.id
                )),
            )
        } else if has_gated {
            (
                false,
                format!(
                    "'{}' gates outward tools but declares no scope — sends are gated but not \
                     restricted to specific conversations.",
                    s.id
                ),
                Fix::AgentPrompt(format!(
                    "Server '{srv}' gates outward tools but has no scope, so the agent can target \
                     any conversation (only the human gate limits it). Set an enforceable scope \
                     ({dims}) — e.g. {{\"chats\": [\"<allowed-id>\"]}} — to restrict it. Then run \
                     doctor_check to confirm `mcp.scope.{srv}`.",
                    srv = s.id
                )),
            )
        } else {
            (
                true,
                format!("'{}' is read-only with no scope (observes all)", s.id),
                Fix::None,
            )
        };
        out.push(mk(
            &format!("mcp.scope.{}", s.id),
            &format!("Conversation scope enforced for '{}'", s.id),
            Severity::Warn,
            ok,
            detail,
            fix,
        ));
    }
    out
}

fn check_upstream_on_path(ws: &Workspace) -> Vec<DoctorCheck> {
    let mut out = Vec::new();
    for s in &ws.mcp_servers {
        let ok = command_resolves(&s.command);
        out.push(mk(
            &format!("mcp.upstream-on-path.{}", s.id),
            &format!("Upstream command for '{}' resolves", s.id),
            Severity::Error,
            ok,
            if ok {
                format!("`{}` found", s.command)
            } else {
                format!("`{}` not found on PATH", s.command)
            },
            if ok {
                Fix::None
            } else {
                Fix::AgentPrompt(format!(
                    "The MCP server '{}' launches `{}`, which is not on PATH. Install it (or fix the \
                     registered command), then run doctor_check to confirm.",
                    s.id, s.command
                ))
            },
        ));
    }
    out
}

/// Per-integration checks driven off `integrations/*/integration.toml` (the
/// contract). A manifest that fails to parse/validate is a single hard failure;
/// otherwise each integration gets a derived-`.mcp.json` drift check, a `scope_dims`
/// sanity check, and an informational health probe. See
/// `docs/engineering/integrations.md`.
fn check_integrations(ws: &Workspace, repo: &Path) -> Vec<DoctorCheck> {
    let integrations = match crate::integration::discover(repo) {
        Ok(i) => i,
        Err(e) => {
            return vec![mk(
                "integration.manifest",
                "Integration manifests parse",
                Severity::Error,
                false,
                format!("an integration.toml is malformed: {e}"),
                Fix::AgentPrompt(
                    "An integration manifest (integrations/*/integration.toml) is malformed. \
                     Read the error, open the offending manifest, and fix it to match the schema \
                     in docs/engineering/integrations.md. Then run doctor_check again."
                        .into(),
                ),
            )];
        }
    };
    let mut out = Vec::new();
    for i in &integrations {
        let id = &i.meta.id;

        // Drift: does .mcp.json warrenServers match what the manifest derives?
        let current = ws.mcp_servers.iter().find(|s| &s.id == id);
        let drifts = crate::integration::drifts(i, current);
        out.push(mk(
            &format!("integration.derived-mcp.{id}"),
            &format!("`.mcp.json` for '{id}' matches its manifest"),
            Severity::Warn,
            !drifts,
            if !drifts {
                format!("'{id}' wiring derived from manifest")
            } else if current.is_none() {
                format!("'{id}' has no `.mcp.json` entry — run `warren integration sync`")
            } else {
                format!("'{id}' `.mcp.json` drifted from its manifest — regenerate")
            },
            Fix::Deterministic,
        ));

        // scope_dims must reference enforceable dimensions.
        let unknown = i.unknown_scope_dims();
        if !unknown.is_empty() {
            let dims = warren_types::scope_dimension_names().join(", ");
            out.push(mk(
                &format!("integration.scope-dims.{id}"),
                &format!("'{id}' scope_dims are enforceable"),
                Severity::Warn,
                false,
                format!(
                    "'{id}' declares scope_dims warren cannot enforce: {}. Enforceable: {dims}.",
                    unknown.join(", ")
                ),
                Fix::AgentPrompt(format!(
                    "Integration '{id}' lists scope_dims warren can't enforce ({}). Re-express them \
                     using enforceable dimensions ({dims}) in integration.toml, then run doctor_check.",
                    unknown.join(", ")
                )),
            ));
        }

        // Health probe — informational (a stopped integration is not an error).
        let h = crate::integration::health(repo, i);
        out.push(mk(
            &format!("integration.health.{id}"),
            &format!("Integration '{id}' is healthy"),
            Severity::Info,
            true,
            format!("[{}] {}", h.kind.label(), h.detail),
            Fix::None,
        ));
    }
    out
}

// ---- helpers ------------------------------------------------------------

fn read_mcp_json(repo: &Path) -> Option<Value> {
    let data = std::fs::read_to_string(repo.join(".mcp.json")).ok()?;
    serde_json::from_str(&data).ok()
}

/// Does `cmd` resolve to an executable? Absolute/relative path → check it exists;
/// bare name → search `$PATH`.
fn command_resolves(cmd: &str) -> bool {
    if cmd.contains('/') {
        return Path::new(cmd).exists();
    }
    let Ok(path) = std::env::var("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(cmd).exists())
}

fn entrypoint_defaults(ws: &Workspace) -> Vec<(String, String)> {
    vec![
        (
            "AGENTS.md".to_string(),
            format!(
                "# {} — warren workspace\n\nThis folder is a warren workspace (isolation boundary).\n\
                 The `warren` MCP server (`.mcp.json`) scopes you to THIS workspace; comms MCPs are\n\
                 reached only through the warren proxy. Propose actuator calls; the human approves.\n",
                ws.display_name
            ),
        ),
        ("AGENT.md".to_string(), "See AGENTS.md.\n".to_string()),
        ("CLAUDE.md".to_string(), "See AGENTS.md.\n".to_string()),
    ]
}

#[allow(clippy::too_many_arguments)]
fn mk(
    id: &str,
    title: &str,
    severity: Severity,
    ok: bool,
    detail: String,
    fix: Fix,
) -> DoctorCheck {
    let status = if ok {
        CheckStatus::Ok
    } else if severity == Severity::Error {
        CheckStatus::Fail
    } else {
        CheckStatus::Warn
    };
    DoctorCheck {
        id: id.to_string(),
        title: title.to_string(),
        severity,
        status,
        detail,
        fix: if ok { Fix::None } else { fix },
    }
}
