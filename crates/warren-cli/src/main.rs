//! `warren` — the command-line surface over [`warren_core::Engine`].
//!
//! Every flow in `docs/user-flows.md` is reachable here (and from the GPUI UI
//! later); both talk to the core over the same narrow API boundary. See
//! `docs/roadmap.md`.

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use warren_core::approval::{Proposal, Proposed};
use warren_core::Engine;
use warren_types::{ScheduleSpec, SensorKind, TaskState};

#[derive(Parser)]
#[command(
    name = "warren",
    version,
    about = "Local-first agent orchestrator with human-in-the-loop gates"
)]
struct Cli {
    /// Override the warren home dir ($WARREN_HOME, else ~/.warren).
    #[arg(long, global = true)]
    home: Option<String>,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Manage workspaces (isolation boundaries).
    #[command(subcommand)]
    Workspace(WorkspaceCmd),
    /// Bind / list sensors (what warren observes).
    #[command(subcommand)]
    Sensor(SensorCmd),
    /// The task list.
    #[command(subcommand)]
    Task(TaskCmd),
    /// The approval queue (the safety gate).
    #[command(subcommand)]
    Queue(QueueCmd),
    /// Cron-like schedules.
    #[command(subcommand)]
    Schedule(ScheduleCmd),
    /// Git sync (commit / push / pull / status).
    #[command(subcommand)]
    Sync(SyncCmd),
    /// Supervise sidecar docker composes (e.g. the WhatsApp bridge).
    #[command(subcommand)]
    Docker(DockerCmd),
    /// Run one scheduler tick in a workspace (fire due schedules).
    Tick { workspace: String },
    /// Run the workspace agent once with an ad-hoc prompt (F6).
    Run { workspace: String, prompt: String },
}

#[derive(Subcommand)]
enum WorkspaceCmd {
    /// Register + scaffold a new workspace (F1).
    Add(WorkspaceAdd),
    /// List workspaces.
    List,
    /// Show one workspace.
    Show { id: String },
    /// Remove a workspace from the registry (leaves the folder on disk).
    Remove { id: String },
}

#[derive(Args)]
struct WorkspaceAdd {
    /// Stable id, e.g. "work".
    id: String,
    /// Folder to use as the workspace repo.
    path: String,
    /// Credential/subscription name for this workspace's agent.
    #[arg(long)]
    credential: String,
    /// Human-readable name (defaults to the id).
    #[arg(long)]
    name: Option<String>,
    /// Optional git remote to auto-push to.
    #[arg(long)]
    remote: Option<String>,
}

#[derive(Subcommand)]
enum SensorCmd {
    /// Bind a sensor to a workspace, scoped to specific channels/chats (F2).
    Add {
        workspace: String,
        /// discord | whatsapp | jira
        kind: String,
        /// Scope key (channel id, chat jid, JQL, ...).
        scope_key: String,
    },
    /// List sensors bound to a workspace.
    List { workspace: String },
}

#[derive(Subcommand)]
enum TaskCmd {
    /// Create a task.
    Add {
        workspace: String,
        title: String,
        #[arg(long, default_value = "")]
        detail: String,
        #[arg(long, default_value = "human")]
        source: String,
        /// Mark this task as require-approval (internal work gates). (F10)
        #[arg(long)]
        checkpoint: bool,
    },
    /// List tasks.
    List { workspace: String },
    /// Show one task.
    Show { workspace: String, id: String },
    /// Set task state: open | in_progress | done | dropped.
    State {
        workspace: String,
        id: String,
        state: String,
    },
    /// Toggle per-task trust: --auto or --checkpoint. (F10)
    Trust {
        workspace: String,
        id: String,
        #[arg(long, conflicts_with = "checkpoint")]
        auto: bool,
        #[arg(long)]
        checkpoint: bool,
    },
}

#[derive(Subcommand)]
enum QueueCmd {
    /// List queued approvals (pending by default).
    List {
        workspace: String,
        #[arg(long)]
        all: bool,
    },
    /// Show one approval request.
    Show { workspace: String, id: String },
    /// Propose an actuator call through the gate (scripting/testing).
    Propose {
        workspace: String,
        /// e.g. git.commit, task.create, whatsapp.send
        actuator: String,
        /// JSON payload.
        #[arg(long, default_value = "{}")]
        payload: String,
        /// Editable draft text (outward sends).
        #[arg(long)]
        draft: Option<String>,
        /// Rationale attached to the request.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Approve a pending request → fires the actuator (F4).
    Approve {
        workspace: String,
        id: String,
        /// Replace the draft text before sending (outward sends).
        #[arg(long)]
        draft: Option<String>,
    },
    /// Reject a pending request → it vanishes (F4).
    Reject { workspace: String, id: String },
}

#[derive(Subcommand)]
enum ScheduleCmd {
    /// Add a schedule: --every-minutes N or --daily-at HH:MM.
    Add {
        workspace: String,
        name: String,
        /// Prompt/command handed to the agent when due.
        command: String,
        #[arg(long, conflicts_with = "daily_at")]
        every_minutes: Option<u64>,
        #[arg(long)]
        daily_at: Option<String>,
    },
    List {
        workspace: String,
    },
    Remove {
        workspace: String,
        id: String,
    },
}

#[derive(Subcommand)]
enum SyncCmd {
    /// Export durable state to text and commit it.
    Commit {
        workspace: String,
        #[arg(long, default_value = "chore: warren snapshot")]
        message: String,
    },
    Push {
        workspace: String,
    },
    Pull {
        workspace: String,
    },
    Status {
        workspace: String,
    },
}

#[derive(Subcommand)]
enum DockerCmd {
    Up { compose_file: String },
    Down { compose_file: String },
    Restart { compose_file: String },
    Status { compose_file: String },
}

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
        Command::Sensor(c) => sensor(&mut eng, c)?,
        Command::Task(c) => task(&eng, c)?,
        Command::Queue(c) => queue(&eng, c)?,
        Command::Schedule(c) => schedule(&eng, c)?,
        Command::Sync(c) => sync(&eng, c)?,
        Command::Docker(c) => docker(&eng, c)?,
        Command::Tick { workspace } => {
            let fired = eng.tick(&workspace)?;
            if fired.is_empty() {
                println!("no schedules due");
            }
            for (s, r) in fired {
                println!("ran {} ({}) → success={}", s.name, s.id, r.success);
            }
        }
        Command::Run { workspace, prompt } => {
            let r = eng.run(&workspace, &prompt)?;
            print!("{}", r.stdout);
            if !r.stderr.is_empty() {
                eprint!("{}", r.stderr);
            }
            if !r.success {
                anyhow::bail!("agent run failed");
            }
        }
    }
    Ok(())
}

fn workspace(eng: &mut Engine, c: WorkspaceCmd) -> Result<()> {
    match c {
        WorkspaceCmd::Add(a) => {
            let name = a.name.clone().unwrap_or_else(|| a.id.clone());
            let ws = eng.add_workspace(&a.id, &name, &a.path, &a.credential, a.remote)?;
            println!("added workspace '{}' at {}", ws.id, ws.repo_path);
            println!("scaffolded + committed. Bind a sensor with `warren sensor add`.");
        }
        WorkspaceCmd::List => {
            let list = eng.list_workspaces();
            if list.is_empty() {
                println!("no workspaces — add one with `warren workspace add`");
            }
            for w in list {
                println!(
                    "{:<12} {:<20} cred={:<12} sensors={} {}",
                    w.id,
                    w.display_name,
                    w.credential_ref.name,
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

fn sensor(eng: &mut Engine, c: SensorCmd) -> Result<()> {
    match c {
        SensorCmd::Add {
            workspace,
            kind,
            scope_key,
        } => {
            let k = SensorKind::parse(&kind)
                .ok_or_else(|| anyhow::anyhow!("unknown sensor kind: {kind}"))?;
            eng.bind_sensor(&workspace, k, serde_json::json!({ "scope_key": scope_key }))?;
            println!("bound {kind} sensor scoped to '{scope_key}' on '{workspace}'");
        }
        SensorCmd::List { workspace } => {
            let w = eng.get_workspace(&workspace)?;
            if w.sensors.is_empty() {
                println!("no sensors bound — warren observes nothing here");
            }
            for s in &w.sensors {
                println!("{:<10} {}", s.kind.as_str(), s.scope);
            }
        }
    }
    Ok(())
}

fn task(eng: &Engine, c: TaskCmd) -> Result<()> {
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
        TaskCmd::List { workspace } => {
            let tasks = eng.list_tasks(&workspace)?;
            if tasks.is_empty() {
                println!("no tasks");
            }
            for t in tasks {
                let trust = if t.auto { "auto" } else { "checkpoint" };
                println!(
                    "{:<14} {:<12} [{}] {}",
                    t.id,
                    format!("{:?}", t.state),
                    trust,
                    t.title
                );
            }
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
    }
    Ok(())
}

fn queue(eng: &Engine, c: QueueCmd) -> Result<()> {
    match c {
        QueueCmd::List { workspace, all } => {
            let items = eng.list_approvals(&workspace, !all)?;
            if items.is_empty() {
                println!("queue empty");
            }
            for a in items {
                println!(
                    "{:<14} {:<16} {:<10} {}",
                    a.id,
                    a.actuator,
                    format!("{:?}", a.state),
                    a.draft.as_deref().unwrap_or("")
                );
            }
        }
        QueueCmd::Show { workspace, id } => {
            let items = eng.list_approvals(&workspace, false)?;
            let a = items
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| anyhow::anyhow!("approval not found: {id}"))?;
            println!("{}", serde_json::to_string_pretty(&a)?);
        }
        QueueCmd::Propose {
            workspace,
            actuator,
            payload,
            draft,
            reason,
        } => {
            let payload: serde_json::Value = serde_json::from_str(&payload)?;
            let mut p = Proposal::new(actuator, payload);
            if let Some(d) = draft {
                p = p.draft(d);
            }
            if let Some(r) = reason {
                p = p.reason(r);
            }
            p = p.source("cli");
            match eng.propose(&workspace, p)? {
                Proposed::Executed { request, result } => {
                    println!("auto-fired {} → {}", request.actuator, result);
                }
                Proposed::Pending(r) => {
                    println!(
                        "queued {} as {} — approve with `warren queue approve {} {}`",
                        r.actuator, r.id, workspace, r.id
                    );
                }
                Proposed::Forbidden(r) => {
                    println!("forbidden by policy: {}", r.actuator);
                }
            }
        }
        QueueCmd::Approve {
            workspace,
            id,
            draft,
        } => {
            let result = eng.approve(&workspace, &id, draft)?;
            println!("approved {id} → {result}");
        }
        QueueCmd::Reject { workspace, id } => {
            eng.reject(&workspace, &id)?;
            println!("rejected {id}");
        }
    }
    Ok(())
}

fn schedule(eng: &Engine, c: ScheduleCmd) -> Result<()> {
    match c {
        ScheduleCmd::Add {
            workspace,
            name,
            command,
            every_minutes,
            daily_at,
        } => {
            let spec = match (every_minutes, daily_at) {
                (Some(m), None) => ScheduleSpec::EveryMinutes { minutes: m },
                (None, Some(hhmm)) => {
                    let (h, m) = parse_hhmm(&hhmm)?;
                    ScheduleSpec::DailyAt { hour: h, minute: m }
                }
                _ => anyhow::bail!("pass exactly one of --every-minutes or --daily-at HH:MM"),
            };
            let s = eng.add_schedule(&workspace, &name, spec, &command)?;
            println!("added schedule {} — {}", s.id, s.name);
        }
        ScheduleCmd::List { workspace } => {
            let list = eng.list_schedules(&workspace)?;
            if list.is_empty() {
                println!("no schedules");
            }
            for s in list {
                println!(
                    "{:<14} {:<20} {:?} enabled={} cmd={:?}",
                    s.id, s.name, s.spec, s.enabled, s.command
                );
            }
        }
        ScheduleCmd::Remove { workspace, id } => {
            eng.remove_schedule(&workspace, &id)?;
            println!("removed schedule {id}");
        }
    }
    Ok(())
}

fn sync(eng: &Engine, c: SyncCmd) -> Result<()> {
    match c {
        SyncCmd::Commit { workspace, message } => {
            let committed = eng.commit(&workspace, &message)?;
            println!(
                "{}",
                if committed {
                    "committed"
                } else {
                    "nothing to commit"
                }
            );
        }
        SyncCmd::Push { workspace } => {
            eng.push(&workspace)?;
            println!("pushed");
        }
        SyncCmd::Pull { workspace } => {
            eng.pull(&workspace)?;
            println!("pulled + rebuilt working db");
        }
        SyncCmd::Status { workspace } => {
            print!("{}", eng.sync_status(&workspace)?);
        }
    }
    Ok(())
}

fn docker(eng: &Engine, c: DockerCmd) -> Result<()> {
    use std::path::Path;
    match c {
        DockerCmd::Up { compose_file } => {
            eng.docker_up(Path::new(&compose_file))?;
            println!("up");
        }
        DockerCmd::Down { compose_file } => {
            eng.docker_down(Path::new(&compose_file))?;
            println!("down");
        }
        DockerCmd::Restart { compose_file } => {
            eng.docker_restart(Path::new(&compose_file))?;
            println!("restarted");
        }
        DockerCmd::Status { compose_file } => {
            print!("{}", eng.docker_status(Path::new(&compose_file))?);
        }
    }
    Ok(())
}

fn parse_hhmm(s: &str) -> Result<(u8, u8)> {
    let (h, m) = s
        .split_once(':')
        .ok_or_else(|| anyhow::anyhow!("expected HH:MM, got {s}"))?;
    Ok((h.parse()?, m.parse()?))
}
