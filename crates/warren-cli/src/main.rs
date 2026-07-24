//! `warren` — the command-line surface over [`warren_core::Engine`].
//!
//! Every flow in `docs/product/user-flows.md` is reachable here (and from the GPUI UI
//! later); both talk to the core over the same narrow API boundary. See
//! `docs/planning/roadmap.md`.

mod cli;
mod commands;
mod output;

use anyhow::Result;
use clap::Parser;
use warren_core::Engine;

use cli::{Cli, Command};
use commands::{
    agent, doctor, feed, integration, mcp, queue, schedule, session, sync, task, timer, update,
    workflow, workspace,
};

fn engine(cli: &Cli) -> Result<Engine> {
    Ok(match &cli.home {
        Some(h) => Engine::open(h)?,
        None => Engine::open_default()?,
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut eng = engine(&cli)?;
    match cli.cmd {
        Command::Workspace(c) => workspace(&mut eng, c)?,
        Command::Agent(c) => agent(&mut eng, c)?,
        // Command::Sensor(c) => sensor(&mut eng, c)?,  // sensor surface commented out for now
        Command::Mcp(c) => mcp(&mut eng, c)?,
        Command::Doctor(c) => doctor(&eng, c)?,
        Command::Task(c) => task(&eng, c)?,
        Command::Feed(c) => feed(&eng, c)?,
        Command::Queue(c) => queue(&eng, c)?,
        Command::Workflow(c) => workflow(&eng, c)?,
        Command::Schedule(c) => schedule(&eng, c)?,
        Command::Sync(c) => sync(&eng, c)?,
        Command::Integration(c) => integration(&eng, c)?,
        Command::Tick { workspace } => {
            // One id → tick it. None → tick every workspace, so a single timer
            // covers workspaces added after the timer was installed.
            let targets: Vec<String> = match workspace {
                Some(ws) => vec![ws],
                None => eng.list_workspaces().iter().map(|w| w.id.clone()).collect(),
            };
            let multi = targets.len() != 1;
            for ws in targets {
                if multi {
                    println!("# {ws}");
                }
                let fired = eng.tick(&ws)?;
                if fired.is_empty() {
                    println!("no schedules due");
                }
                for (s, r) in fired {
                    let status = if r.success {
                        "launched"
                    } else {
                        "FAILED to launch"
                    };
                    println!("{status} {} ({})", s.name, s.id);
                    if let Some(sid) = &r.session_id {
                        println!("  resume: claude -r {sid} (in the workspace folder)");
                    }
                    if let Some(t) = &r.tmux_session {
                        println!("  live:   tmux attach -t {t}");
                    }
                    if !r.success && !r.stderr.trim().is_empty() {
                        eprintln!("  error:  {}", r.stderr.trim());
                    }
                }
            }
        }
        Command::Run { workspace, prompt } => {
            let r = eng.run(&workspace, &prompt)?;
            print!("{}", r.stdout);
            if !r.stderr.is_empty() {
                eprint!("{}", r.stderr);
            }
            if let Some(sid) = &r.session_id {
                eprintln!("session {sid} — resume: claude -r {sid} (in the workspace folder)");
            }
            if !r.success {
                anyhow::bail!("agent run failed");
            }
        }
        Command::Session(c) => session(&eng, c)?,
        Command::Timer(c) => timer(&eng, cli.home.as_deref(), c)?,
        Command::Update { args } => update(args)?,
    }
    Ok(())
}
