//! `warren integration` — spawn + health-check declared adapters.

use anyhow::Result;
use warren_core::Engine;

use crate::cli::IntegrationCmd;

pub(crate) fn integration(eng: &Engine, c: IntegrationCmd) -> Result<()> {
    match c {
        IntegrationCmd::List { workspace } => {
            let integrations = eng.list_integrations(&workspace)?;
            if integrations.is_empty() {
                println!("no integrations (add integrations/<id>/integration.toml)");
                return Ok(());
            }
            for i in &integrations {
                let h = eng.integration_health(&workspace, &i.meta.id)?;
                let mark = if h.healthy { "✔" } else { "•" };
                let name = if i.meta.display_name.is_empty() {
                    i.meta.id.clone()
                } else {
                    i.meta.display_name.clone()
                };
                println!(
                    "{mark} {:<16} [{}] {name} — {}",
                    i.meta.id,
                    i.meta.kind.label(),
                    h.detail
                );
            }
        }
        IntegrationCmd::Up { workspace, id } => {
            eng.integration_up(&workspace, &id)?;
            println!("up '{id}' (wiring synced to .mcp.json)");
        }
        IntegrationCmd::Down { workspace, id } => {
            eng.integration_down(&workspace, &id)?;
            println!("down '{id}'");
        }
        IntegrationCmd::Restart { workspace, id } => {
            eng.integration_restart(&workspace, &id)?;
            println!("restarted '{id}'");
        }
        IntegrationCmd::Stop { workspace, id } => {
            eng.integration_stop(&workspace, &id)?;
            println!("stopped '{id}' (container kept)");
        }
        IntegrationCmd::Start { workspace, id } => {
            eng.integration_start(&workspace, &id)?;
            println!("started '{id}'");
        }
        IntegrationCmd::Status { workspace, id } => {
            let h = eng.integration_health(&workspace, &id)?;
            println!("{}", serde_json::to_string_pretty(&h)?);
        }
        IntegrationCmd::Sync { workspace } => {
            let ids = eng.sync_integrations(&workspace)?;
            if ids.is_empty() {
                println!("no integrations to sync");
            } else {
                println!("synced .mcp.json from manifests: {}", ids.join(", "));
            }
        }
    }
    Ok(())
}
