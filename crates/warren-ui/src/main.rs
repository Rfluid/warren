//! Warren desktop UI.
//!
//! The real target is **GPUI** (Zed's Rust GPU UI), consumed as a git dependency
//! once a rev is pinned (see `Cargo.toml`). GPUI needs a system GPU/font stack to
//! build, so until it is wired this binary renders a **text dashboard over the
//! same `warren-core` API boundary** the GPUI views will use. That keeps the
//! thin-client architecture honest today: the UI holds no state or policy — it
//! only reads/writes through [`warren_core::Engine`] (see `docs/architecture.md`).
//!
//! Planned GPUI views (1:1 with what this dashboard prints):
//!   - Workspace switcher
//!   - Approval queue (approve / reject inline)
//!   - Proposed tasks & follow-ups
//!   - Schedule + docker/bridge health

use anyhow::Result;
use warren_core::Engine;

fn main() -> Result<()> {
    let eng = Engine::open_default()?;

    println!("warren-ui — text dashboard (GPUI views pending; same core API)\n");

    let workspaces = eng.list_workspaces();
    if workspaces.is_empty() {
        println!(
            "No workspaces yet. Add one: `warren workspace add <id> <path> --credential <name>`"
        );
        return Ok(());
    }

    println!("WORKSPACES");
    for w in workspaces {
        println!(
            "  • {} ({})  cred={}  sensors={}",
            w.id,
            w.display_name,
            w.credential_ref.name,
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

        let schedules = eng.list_schedules(&w.id).unwrap_or_default();
        println!("SCHEDULES ({})", schedules.len());
        for s in &schedules {
            println!("  [{}] {} {:?} enabled={}", s.id, s.name, s.spec, s.enabled);
        }
    }

    Ok(())
}
