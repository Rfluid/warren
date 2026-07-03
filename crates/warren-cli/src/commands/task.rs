//! `warren task` — the task list.

use anyhow::Result;
use warren_core::Engine;
use warren_types::TaskState;

use crate::cli::TaskCmd;
use crate::output::print_page_footer;

pub(crate) fn task(eng: &Engine, c: TaskCmd) -> Result<()> {
    match c {
        TaskCmd::Add {
            workspace,
            title,
            detail,
            source,
            checkpoint,
        } => {
            let t = eng.create_task(&workspace, &title, &detail, &source, !checkpoint)?;
            println!("created task {} — {}", t.id, t.title);
        }
        TaskCmd::List {
            workspace,
            state,
            limit,
            offset,
        } => {
            let filter = state
                .iter()
                .map(|s| TaskState::parse(s).ok_or_else(|| anyhow::anyhow!("bad state: {s}")))
                .collect::<anyhow::Result<Vec<_>>>()?;
            let (tasks, total) = eng.list_tasks_page(&workspace, &filter, limit, offset)?;
            if tasks.is_empty() {
                println!("no tasks");
            }
            for t in &tasks {
                let trust = if t.auto { "auto" } else { "checkpoint" };
                println!(
                    "{:<14} {:<12} [{}] {}",
                    t.id,
                    format!("{:?}", t.state),
                    trust,
                    t.title
                );
            }
            print_page_footer(tasks.len(), total, offset);
        }
        TaskCmd::Show { workspace, id } => {
            let t = eng.get_task(&workspace, &id)?;
            println!("{}", serde_json::to_string_pretty(&t)?);
        }
        TaskCmd::State {
            workspace,
            id,
            state,
        } => {
            let s =
                TaskState::parse(&state).ok_or_else(|| anyhow::anyhow!("bad state: {state}"))?;
            let t = eng.set_task_state(&workspace, &id, s)?;
            println!("task {} → {:?}", t.id, t.state);
        }
        TaskCmd::Trust {
            workspace,
            id,
            auto,
            checkpoint,
        } => {
            if !auto && !checkpoint {
                anyhow::bail!("pass --auto or --checkpoint");
            }
            let t = eng.set_task_auto(&workspace, &id, auto)?;
            println!(
                "task {} trust → {}",
                t.id,
                if t.auto { "auto" } else { "checkpoint" }
            );
        }
        TaskCmd::Remove { workspace, id } => {
            eng.delete_task(&workspace, &id)?;
            println!("deleted task {id}");
        }
    }
    Ok(())
}
