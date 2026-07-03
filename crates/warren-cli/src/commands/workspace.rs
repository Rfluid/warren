//! `warren workspace` — manage workspaces (isolation boundaries).

use anyhow::Result;
use warren_core::Engine;

use crate::cli::WorkspaceCmd;

pub(crate) fn workspace(eng: &mut Engine, c: WorkspaceCmd) -> Result<()> {
    match c {
        WorkspaceCmd::Add(a) => {
            let name = a.name.clone().unwrap_or_else(|| a.id.clone());
            let ws = eng.add_workspace(&a.id, &name, &a.path, a.agent.as_deref(), a.remote)?;
            println!("added workspace '{}' at {}", ws.id, ws.repo_path);
            println!("scaffolded + committed. Wrap an upstream MCP server with `warren mcp add`.");
        }
        WorkspaceCmd::List => {
            let list = eng.list_workspaces();
            if list.is_empty() {
                println!("no workspaces — add one with `warren workspace add`");
            }
            for w in list {
                println!(
                    "{:<12} {:<20} agent={:<12} sensors={} {}",
                    w.id,
                    w.display_name,
                    w.agent_ref.as_deref().unwrap_or("default"),
                    w.sensors.len(),
                    w.repo_path
                );
            }
        }
        WorkspaceCmd::Show { id } => {
            let w = eng.get_workspace(&id)?;
            println!("{}", serde_json::to_string_pretty(w)?);
        }
        WorkspaceCmd::Remove { id } => {
            eng.remove_workspace(&id)?;
            println!("removed '{id}' from registry (folder left on disk)");
        }
    }
    Ok(())
}
