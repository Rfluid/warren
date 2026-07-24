//! `warren session` — inspect / kill live (tmux) agent sessions.

use anyhow::Result;
use warren_core::Engine;

use crate::cli::SessionCmd;

pub(crate) fn session(eng: &Engine, c: SessionCmd) -> Result<()> {
    match c {
        SessionCmd::List { workspace } => {
            let list = eng.list_sessions(&workspace)?;
            if list.is_empty() {
                println!("no live sessions");
            }
            let at = now_secs();
            for s in list {
                let attached = if s.attached { "attached" } else { "idle" };
                println!(
                    "{:<48} {:>8} ({}m since activity)  resume: claude -r {}",
                    s.name,
                    attached,
                    s.idle_secs(at) / 60,
                    s.session_id,
                );
            }
        }
        SessionCmd::Kill { workspace, target } => {
            let s = eng.kill_session(&workspace, &target)?;
            println!(
                "killed {} — Claude session preserved: claude -r {}",
                s.name, s.session_id
            );
        }
        SessionCmd::KillIdle {
            workspace,
            idle_minutes,
        } => {
            let killed = eng.kill_idle_sessions(&workspace, idle_minutes * 60)?;
            if killed.is_empty() {
                println!("no idle sessions");
            }
            for s in &killed {
                println!("killed {} — resume: claude -r {}", s.name, s.session_id);
            }
        }
        SessionCmd::KillAll { workspace } => {
            let killed = eng.kill_all_sessions(&workspace)?;
            if killed.is_empty() {
                println!("no live sessions");
            }
            for s in &killed {
                println!("killed {} — resume: claude -r {}", s.name, s.session_id);
            }
        }
    }
    Ok(())
}

/// Current time in epoch seconds (for idle reporting).
fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
