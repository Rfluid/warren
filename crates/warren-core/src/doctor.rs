//! Workspace doctor — "is this a well-formed warren workspace?"
//!
//! Each [`DoctorCheck`] reports a status + how to resolve it: a deterministic fix
//! warren can apply ([`fix`]), or a ready agent prompt the human pastes to the
//! workspace agent (which runs `doctor_fix` over MCP). Every workspace-setup
//! feature must add a check here (conventions invariant 7). See
//! `docs/engineering/doctor.md`.

use std::path::Path;

use warren_types::{DoctorReport, Workspace};

use crate::error::{Error, Result};
use crate::registry::Registry;

mod checks;

use checks::{
    check_direct_servers, check_entrypoints, check_gitignore, check_integrations,
    check_proxy_entries, check_recall_index, check_scope, check_state_dir, check_unwrapped_outward,
    check_upstream_on_path, check_warren_entry, read_mcp_json,
};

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
