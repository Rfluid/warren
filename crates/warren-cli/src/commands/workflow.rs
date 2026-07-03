//! `warren workflow` — named, reusable agent prompts.

use anyhow::Result;
use warren_core::Engine;

use crate::cli::WorkflowCmd;

pub(crate) fn workflow(eng: &Engine, c: WorkflowCmd) -> Result<()> {
    match c {
        WorkflowCmd::Add {
            workspace,
            name,
            command,
            args,
            agent,
        } => {
            let w = eng.add_workflow(&workspace, &name, &command, args, agent)?;
            println!("added workflow {} — {}", w.id, w.name);
        }
        WorkflowCmd::List { workspace } => {
            let list = eng.list_workflows(&workspace)?;
            if list.is_empty() {
                println!("no workflows");
            }
            for w in list {
                println!(
                    "{:<14} {:<20} agent={} cmd={:?} args={:?}",
                    w.id,
                    w.name,
                    w.agent_ref.as_deref().unwrap_or("(workspace)"),
                    w.command,
                    w.args
                );
            }
        }
        WorkflowCmd::Update {
            workspace,
            id,
            name,
            command,
            args,
            clear_args,
            agent,
            clear_agent,
        } => {
            let args = if clear_args || !args.is_empty() {
                Some(args)
            } else {
                None
            };
            // `--clear-agent` wins; `--agent X` sets; neither leaves it untouched.
            let agent_ref = if clear_agent {
                Some(None)
            } else {
                agent.map(Some)
            };
            let w = eng.update_workflow(
                &workspace,
                &id,
                name.as_deref(),
                command.as_deref(),
                args,
                agent_ref,
            )?;
            println!("updated workflow {} — {}", w.id, w.name);
        }
        WorkflowCmd::Remove { workspace, id } => {
            eng.remove_workflow(&workspace, &id)?;
            println!("removed workflow {id}");
        }
        WorkflowCmd::Run { workspace, id } => {
            let (w, _result) = eng.run_workflow(&workspace, &id)?;
            println!("launched workflow {} — {}", w.id, w.name);
        }
    }
    Ok(())
}
