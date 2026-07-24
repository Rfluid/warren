//! `warren schedule` — cron-like schedules (each runs a workflow).

use anyhow::Result;
use warren_core::Engine;
use warren_types::ScheduleSpec;

use crate::cli::ScheduleCmd;

pub(crate) fn schedule(eng: &Engine, c: ScheduleCmd) -> Result<()> {
    match c {
        ScheduleCmd::Add {
            workspace,
            name,
            workflow_id,
            cron,
            agent,
            wake,
        } => {
            let spec = ScheduleSpec::new(cron);
            let s = eng.add_schedule(&workspace, &name, spec, &workflow_id, agent, wake)?;
            println!(
                "added schedule {} — {} (workflow {})",
                s.id, s.name, s.workflow_id
            );
            if s.wake {
                println!("  wake on — run `warren timer wake-sync` (sudo) to arm the RTC alarm");
            }
        }
        ScheduleCmd::List { workspace } => {
            let list = eng.list_schedules(&workspace)?;
            if list.is_empty() {
                println!("no schedules");
            }
            for s in list {
                println!(
                    "{:<14} {:<20} {:?} enabled={} wake={} workflow={} agent={}",
                    s.id,
                    s.name,
                    s.spec,
                    s.enabled,
                    s.wake,
                    s.workflow_id,
                    s.agent_ref.as_deref().unwrap_or("(workflow)")
                );
            }
        }
        ScheduleCmd::Wake {
            workspace,
            id,
            state,
        } => {
            let on = match state.as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                _ => anyhow::bail!("state must be `on` or `off`"),
            };
            let s = eng.set_schedule_wake(&workspace, &id, on)?;
            println!("schedule {} wake={}", s.id, s.wake);
            println!("  run `warren timer wake-sync` (sudo) to apply the RTC alarm change");
        }
        ScheduleCmd::Remove { workspace, id } => {
            eng.remove_schedule(&workspace, &id)?;
            println!("removed schedule {id}");
        }
    }
    Ok(())
}
