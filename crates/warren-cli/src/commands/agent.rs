//! `warren agent` — manage agent backends.

use anyhow::Result;
use warren_core::Engine;
use warren_types::{AgentKind, CustomLaunch, PromptDelivery};

use crate::cli::AgentCmd;

pub(crate) fn agent(eng: &mut Engine, c: AgentCmd) -> Result<()> {
    match c {
        AgentCmd::List => {
            let agents = eng.list_agents();
            if agents.is_empty() {
                println!("no agents");
            }
            for a in agents {
                println!(
                    "{:<16} {:<14} {}{}",
                    a.id,
                    a.display_name,
                    a.command,
                    if a.is_default { "  (default)" } else { "" }
                );
            }
        }
        AgentCmd::Add {
            id,
            kind,
            name,
            command,
            headless,
            prompt,
        } => {
            let k = AgentKind::parse(&kind)
                .ok_or_else(|| anyhow::anyhow!("unknown agent kind: {kind}"))?;
            let custom = (k == AgentKind::Custom).then(|| CustomLaunch {
                interactive: !headless,
                prompt: prompt
                    .as_deref()
                    .map(parse_prompt_delivery)
                    .unwrap_or_default(),
            });
            let a = eng.add_agent(
                &id,
                name.as_deref().unwrap_or(""),
                k,
                command.as_deref().unwrap_or(""),
                custom,
            )?;
            println!("added agent '{}' → {}", a.id, a.command);
        }
        AgentCmd::Remove { id } => {
            eng.remove_agent(&id)?;
            println!("removed agent '{id}'");
        }
        AgentCmd::Default { id } => {
            eng.set_default_agent(&id)?;
            println!("'{id}' is now the default agent");
        }
    }
    Ok(())
}

/// Parse a Custom agent's prompt-delivery spec: `positional` (default), `stdin`,
/// `env`, or `flag:<flag>` (e.g. `flag:-p`).
fn parse_prompt_delivery(s: &str) -> PromptDelivery {
    let s = s.trim();
    match s.to_ascii_lowercase().as_str() {
        "stdin" => PromptDelivery::Stdin,
        "env" | "env_only" | "envonly" => PromptDelivery::EnvOnly,
        lower if lower.starts_with("flag") => {
            let flag = s.split_once(':').map(|(_, f)| f.trim()).unwrap_or("-p");
            PromptDelivery::Flag(flag.to_string())
        }
        _ => PromptDelivery::Positional,
    }
}
