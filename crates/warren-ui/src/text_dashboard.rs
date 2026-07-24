//! Text dashboard — the no-GPU fallback surface.
//!
//! Renders the same workspace data the GPUI app shows, over the SAME
//! [`warren_core::Engine`] boundary, but as plain stdout. Always compiled (it is
//! the `--no-default-features` build) so `warren-ui` is never bricked on a host
//! without a GPU/display/font stack. The GPUI app (default `desktop` feature) is
//! the real surface.

use anyhow::Result;
use warren_core::Engine;

pub fn run() -> Result<()> {
    let eng = Engine::open_default()?;

    println!("warren-ui — text dashboard (no-GPU fallback; same core API)\n");

    let workspaces = eng.list_workspaces();
    if workspaces.is_empty() {
        println!("No workspaces yet. Add one: `warren workspace add <id> <path> [--agent <id>]`");
        return Ok(());
    }

    println!("WORKSPACES");
    for w in workspaces {
        println!(
            "  • {} ({})  agent={}  sensors={}",
            w.id,
            w.display_name,
            w.agent_ref.as_deref().unwrap_or("default"),
            w.sensors.len()
        );
    }

    for w in workspaces {
        println!("\n── {} ─────────────────────────────", w.id);

        let pending = eng.list_approvals(&w.id, true).unwrap_or_default();
        println!("APPROVAL QUEUE ({} pending)", pending.len());
        for a in &pending {
            println!(
                "  [{}] {} {}",
                a.id,
                a.actuator,
                a.draft.as_deref().unwrap_or("")
            );
        }

        let tasks = eng.list_tasks(&w.id).unwrap_or_default();
        println!("TASKS ({})", tasks.len());
        for t in tasks.iter().take(10) {
            println!("  [{}] {:?}  {}", t.id, t.state, t.title);
        }

        let workflows = eng.list_workflows(&w.id).unwrap_or_default();
        println!("WORKFLOWS ({})", workflows.len());
        for wf in &workflows {
            println!("  [{}] {}", wf.id, wf.name);
        }

        let schedules = eng.list_schedules(&w.id).unwrap_or_default();
        println!("SCHEDULES ({})", schedules.len());
        for s in &schedules {
            println!(
                "  [{}] {} {:?} enabled={} workflow={}",
                s.id, s.name, s.spec, s.enabled, s.workflow_id
            );
        }
    }

    Ok(())
}
