use std::path::Path;

use warren_types::Workspace;

use crate::error::Result;

/// Lay down the agent-agnostic workspace skeleton: `.agent/` dirs, the
/// `AGENT.md`/`AGENTS.md`/`CLAUDE.md` entrypoints, `state/`, and a `.gitignore`
/// that keeps the working `.db`, the recall index and credentials out of git.
pub(super) fn scaffold_workspace(repo_path: &Path, ws: &Workspace) -> Result<()> {
    std::fs::create_dir_all(repo_path)?;
    for d in [
        ".agent/memory/facts",
        ".agent/memory/patterns",
        ".agent/memory/lessons",
        ".agent/audit",
        ".agent/context",
        "state",
        ".warren",
    ] {
        std::fs::create_dir_all(repo_path.join(d))?;
    }

    write_if_absent(
        &repo_path.join(".gitignore"),
        "# Warren working state — rebuilt from state/*.json on pull.\n\
         .warren/\n\
         # Memory recall index — the only ephemeral piece.\n\
         .warren/index/\n\
         # Secrets never enter git.\n\
         credentials/\n",
    )?;

    let agents_md = format!(
        "# {} — warren workspace\n\n\
         This folder is a warren workspace (isolation boundary). Warren provisions\n\
         and git-syncs it; \"talking to warren\" = running your agent inside it.\n\n\
         - Durable state: `state/*.json` (git-synced as text; SQLite rebuilt on pull).\n\
         - Audit trail: `.agent/audit/`.\n\
         - Memory: `.agent/memory/` (MD, diffable).\n\n\
         Agent: `{}`. The agent's command carries its own login/config. Sensors are\n\
         bound per workspace; until bound, the agent observes nothing.\n\n\
         ## warren MCP tools\n\n\
         `.mcp.json` wires the `warren` MCP server (the `warren-mcp` binary) scoped\n\
         to THIS workspace. Through it you can read tasks/queue/schedules/sensors,\n\
         manage your tasks and schedules, and **propose** actuator calls.\n\n\
         You can NOT approve or reject — outward sends (`*.send`, `jira.comment`,\n\
         `email.send`) always wait for the human in the approval queue. Propose\n\
         them with a draft; the human edits and approves. Internal work\n\
         (`git.commit`, `task.*`, `memory.write`) auto-fires when proposed.\n",
        ws.display_name,
        ws.agent_ref.as_deref().unwrap_or("default")
    );
    write_if_absent(&repo_path.join("AGENTS.md"), &agents_md)?;
    write_if_absent(&repo_path.join("AGENT.md"), "See AGENTS.md.\n")?;
    write_if_absent(&repo_path.join("CLAUDE.md"), "See AGENTS.md.\n")?;

    // Wire the per-workspace warren MCP server. A fresh workspace has no proxied
    // upstreams yet; they are added later under the `.mcp.json` `warrenServers`
    // key (see `mcp_file`). Portable on purpose: only ids are baked in (the
    // machine-local `$WARREN_HOME` is resolved at runtime), so this file is safe
    // to commit and sync across machines.
    write_if_absent(
        &repo_path.join(".mcp.json"),
        &format!("{}\n", serde_json::to_string_pretty(&mcp_json(ws))?),
    )?;
    Ok(())
}

/// Build the initial `.mcp.json` for a freshly scaffolded workspace: just the
/// `warren` core server (plus a proxy stub for any pre-existing server, normally
/// none). Once servers are registered, `mcp_file` owns the file and keeps the
/// `mcpServers` stubs in sync with `warrenServers`. The agent reaches every comms
/// MCP only through warren (invariant 6).
fn mcp_json(ws: &Workspace) -> serde_json::Value {
    // Portable on purpose: only ids are baked in (no machine-local paths), so the
    // file is safe to commit/sync. `warren-mcp` finds the registry via
    // `Registry::default_home()`, which resolves the real home even without $HOME.
    let mut servers = serde_json::Map::new();
    servers.insert(
        "warren".to_string(),
        serde_json::json!({
            "command": "warren-mcp",
            "env": { "WARREN_WORKSPACE": ws.id }
        }),
    );
    for s in &ws.mcp_servers {
        servers.insert(
            s.id.clone(),
            serde_json::json!({
                "command": "warren-mcp",
                "args": ["proxy", s.id],
                "env": { "WARREN_WORKSPACE": ws.id }
            }),
        );
    }
    serde_json::json!({ "mcpServers": servers })
}

fn write_if_absent(path: &Path, contents: &str) -> Result<()> {
    if !path.exists() {
        std::fs::write(path, contents)?;
    }
    Ok(())
}
