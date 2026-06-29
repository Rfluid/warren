//! `warren` — the command-line surface over [`warren_core::Engine`].
//!
//! Every flow in `docs/product/user-flows.md` is reachable here (and from the GPUI UI
//! later); both talk to the core over the same narrow API boundary. See
//! `docs/planning/roadmap.md`.

use std::collections::BTreeMap;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use warren_core::approval::{Proposal, Proposed};
use warren_core::Engine;
use warren_types::{
    // NOTE: `SensorKind` import commented out with the sensor surface. See
    // .agent/audit/tasks/2026/06/2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now/
    AgentKind,
    CustomLaunch,
    McpServer,
    PromptDelivery,
    ScheduleSpec,
    /* SensorKind, */ TaskState,
    WrapPolicy,
};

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
    /// Manage agent backends (machine-local, reused across workspaces).
    #[command(subcommand)]
    Agent(AgentCmd),
    // Sensor surface commented out for now (sensors are wrapped MCP servers →
    // `warren mcp`). Re-enable per the follow-up audit task:
    // 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
    // /// Bind / list sensors (what warren observes). Deprecated → see `warren mcp`.
    // #[command(subcommand)]
    // Sensor(SensorCmd),
    /// Register + wrap upstream MCP servers (sensors/actuators via the proxy gate).
    #[command(subcommand)]
    Mcp(McpCmd),
    /// Workspace health checks + fixes (F12).
    #[command(subcommand)]
    Doctor(DoctorCmd),
    /// The task list.
    #[command(subcommand)]
    Task(TaskCmd),
    /// The feed: read-only briefs (digests) the agent posts for you to read.
    #[command(subcommand)]
    Feed(FeedCmd),
    /// The approval queue (the safety gate).
    #[command(subcommand)]
    Queue(QueueCmd),
    /// Named, reusable agent prompts you can run any time or schedule.
    #[command(subcommand)]
    Workflow(WorkflowCmd),
    /// Cron-like schedules (each runs a workflow).
    #[command(subcommand)]
    Schedule(ScheduleCmd),
    /// Git sync (commit / push / pull / status).
    #[command(subcommand)]
    Sync(SyncCmd),
    /// Integrations: spawn + health-check declared adapters (integration.toml).
    #[command(subcommand)]
    Integration(IntegrationCmd),
    /// Run one scheduler tick (fire due schedules). With no workspace, ticks
    /// every registered workspace — this is what the systemd timer invokes.
    Tick { workspace: Option<String> },
    /// Run the workspace agent once with an ad-hoc prompt (F6).
    Run { workspace: String, prompt: String },
    /// Inspect / kill the live (tmux) agent sessions schedules spawn.
    #[command(subcommand)]
    Session(SessionCmd),
    /// Install / remove the systemd user timer that fires schedules on a clock.
    #[command(subcommand)]
    Timer(TimerCmd),
    /// Update warren in place: run the uninstall + install scripts. Inside a
    /// warren source checkout this rebuilds from source (like `just update`);
    /// anywhere else it fetches the scripts from GitHub and runs them in the
    /// current directory. Extra flags are forwarded to both scripts
    /// (e.g. `warren update --mode release`, `--version v1.2.3`, or
    /// `--components cli,ui` to update only a subset of the binaries).
    Update {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
enum SessionCmd {
    /// List live agent sessions (tmux) in a workspace.
    List { workspace: String },
    /// Kill one session by tmux name or Claude session id. The Claude Code
    /// transcript persists (resume later with `claude -r <id>`).
    Kill { workspace: String, target: String },
    /// Kill idle sessions: no client attached and no activity for a while.
    KillIdle {
        workspace: String,
        /// Idle threshold in minutes.
        #[arg(long, default_value_t = 30)]
        idle_minutes: i64,
    },
    /// Kill all live sessions in a workspace (transcripts persist).
    KillAll { workspace: String },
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
    /// Agent backend id to run (defaults to the registry's default agent).
    #[arg(long)]
    agent: Option<String>,
    /// Human-readable name (defaults to the id).
    #[arg(long)]
    name: Option<String>,
    /// Optional git remote to auto-push to.
    #[arg(long)]
    remote: Option<String>,
}

#[derive(Subcommand)]
enum AgentCmd {
    /// List registered agent backends.
    List,
    /// Register a new agent backend.
    Add {
        /// Stable id, e.g. "claude-work".
        id: String,
        /// Backend kind: `claudecode` (default), `codex`, or `custom`.
        #[arg(long, default_value = "claudecode")]
        kind: String,
        /// Human-readable name (defaults to the kind's label).
        #[arg(long)]
        name: Option<String>,
        /// Launch command (defaults to the kind's default, e.g. `claude`;
        /// required for `custom`). Carries its own login/config, e.g.
        /// `CLAUDE_CONFIG_DIR=… claude`.
        #[arg(long)]
        command: Option<String>,
        /// `custom` only: run headless/detached instead of an interactive
        /// (tmux, resumable) session.
        #[arg(long)]
        headless: bool,
        /// `custom` only: how the prompt is delivered — `positional` (default),
        /// `stdin`, `env`, or `flag:<flag>` (e.g. `flag:-p`).
        #[arg(long)]
        prompt: Option<String>,
    },
    /// Remove an agent backend (must not be used by a workspace).
    Remove { id: String },
    /// Mark an agent as the default for new workspaces.
    Default { id: String },
}

// Sensor surface commented out for now — see audit task
// 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
// #[derive(Subcommand)]
// enum SensorCmd {
//     /// Bind a sensor to a workspace, scoped to specific channels/chats (F2).
//     Add {
//         workspace: String,
//         /// discord | whatsapp | jira
//         kind: String,
//         /// Scope key (channel id, chat jid, JQL, ...).
//         scope_key: String,
//     },
//     /// List sensors bound to a workspace.
//     List { workspace: String },
// }

#[derive(Subcommand)]
enum McpCmd {
    /// Register an upstream MCP server warren will front via the proxy.
    Add {
        workspace: String,
        /// Short id (also the `.mcp.json` proxy entry name), e.g. "whatsapp".
        id: String,
        /// Upstream launch program, e.g. "whatsapp-mcp".
        command: String,
        /// Argument passed to the upstream (repeatable). Accepts leading dashes.
        #[arg(long = "arg", allow_hyphen_values = true)]
        args: Vec<String>,
        /// Environment var as KEY=VALUE (repeatable).
        #[arg(long = "env")]
        env: Vec<String>,
    },
    /// Set a server's wrap policy: which tools gate + the scope warren enforces.
    Wrap {
        workspace: String,
        id: String,
        /// Tool that must pass the human gate (repeatable). Fail closed: classify
        /// every outward/destructive tool here.
        #[arg(long = "approval-tool")]
        approval_tool: Vec<String>,
        /// JSON scope warren enforces (allowed chats/channels/JQL).
        #[arg(long)]
        scope: Option<String>,
    },
    /// List registered MCP servers for a workspace.
    List { workspace: String },
    /// Remove a registered server (+ its `.mcp.json` proxy entry).
    Remove { workspace: String, id: String },
}

#[derive(Subcommand)]
enum DoctorCmd {
    /// Run all checks (exit non-zero if any fail).
    Check { workspace: String },
    /// Apply a deterministic fix by check id.
    Fix { workspace: String, check: String },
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
    /// List tasks (newest first, paginated).
    List {
        workspace: String,
        /// Filter by state: open | in_progress | done | dropped. Repeatable
        /// (`--state open --state done`); omit for every state.
        #[arg(long)]
        state: Vec<String>,
        /// Max rows to return (0 = no limit).
        #[arg(long, default_value_t = 50)]
        limit: i64,
        /// Rows to skip.
        #[arg(long, default_value_t = 0)]
        offset: i64,
    },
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
    /// Permanently delete a task.
    Remove { workspace: String, id: String },
}

#[derive(Subcommand)]
enum FeedCmd {
    /// Post a brief (a read-only digest) to the feed.
    Post {
        workspace: String,
        title: String,
        /// Markdown body — the recap/analysis itself.
        body: String,
        #[arg(long, default_value = "human")]
        source: String,
        /// Tag (repeatable), e.g. --tag sales --tag daily.
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// List feed briefs (newest first, paginated).
    List {
        workspace: String,
        /// Only briefs you haven't read yet.
        #[arg(long)]
        unread: bool,
        /// Max rows to return (0 = no limit).
        #[arg(long, default_value_t = 50)]
        limit: i64,
        /// Rows to skip.
        #[arg(long, default_value_t = 0)]
        offset: i64,
    },
    /// Show one brief (full body).
    Show { workspace: String, id: String },
    /// Mark a brief read (default) or unread (--unread).
    Read {
        workspace: String,
        id: String,
        /// Mark it unread instead of read.
        #[arg(long)]
        unread: bool,
    },
    /// Permanently delete a brief.
    Remove { workspace: String, id: String },
}

#[derive(Subcommand)]
enum QueueCmd {
    /// List queued approvals (pending by default, newest first, paginated).
    List {
        workspace: String,
        #[arg(long)]
        all: bool,
        /// Max rows to return (0 = no limit).
        #[arg(long, default_value_t = 50)]
        limit: i64,
        /// Rows to skip.
        #[arg(long, default_value_t = 0)]
        offset: i64,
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
    /// Revise a pending request in place (draft / payload / reason). Stays
    /// pending — this does not approve it.
    Edit {
        workspace: String,
        id: String,
        /// Replace the draft text (outward sends).
        #[arg(long)]
        draft: Option<String>,
        /// Replace the JSON payload.
        #[arg(long)]
        payload: Option<String>,
        /// Replace the rationale.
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
    /// Reject a pending request (F4). Optional --feedback is surfaced to the agent.
    Reject {
        workspace: String,
        id: String,
        #[arg(long)]
        feedback: Option<String>,
    },
}

#[derive(Subcommand)]
enum WorkflowCmd {
    /// Create a workflow (a named, reusable agent prompt).
    Add {
        workspace: String,
        name: String,
        /// Prompt handed to the agent.
        command: String,
        /// Extra CLI flag for the agent binary; repeatable
        /// (e.g. --arg --dangerously-skip-permissions).
        #[arg(long = "arg")]
        args: Vec<String>,
        /// Agent backend id to run this workflow (default: the workspace's agent).
        #[arg(long)]
        agent: Option<String>,
    },
    List {
        workspace: String,
    },
    /// Edit a workflow's name/command/args/agent.
    Update {
        workspace: String,
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        command: Option<String>,
        /// Replace the agent flags; repeatable. Pass `--arg` zero times with
        /// `--clear-args` to empty them.
        #[arg(long = "arg")]
        args: Vec<String>,
        #[arg(long)]
        clear_args: bool,
        /// Set the agent backend that runs this workflow.
        #[arg(long)]
        agent: Option<String>,
        /// Clear the agent override (run with the workspace's agent).
        #[arg(long)]
        clear_agent: bool,
    },
    Remove {
        workspace: String,
        id: String,
    },
    /// Run a workflow once, immediately.
    Run {
        workspace: String,
        id: String,
    },
}

#[derive(Subcommand)]
enum ScheduleCmd {
    /// Add a schedule that runs a workflow on a cron expression (UTC, 5-field).
    /// Example: --cron "30 9 * * *" fires daily at 09:30 UTC.
    Add {
        workspace: String,
        name: String,
        /// Id of the workflow this schedule runs.
        workflow_id: String,
        /// Standard 5-field cron expression (min hour dom month dow, UTC).
        #[arg(long)]
        cron: String,
        /// Agent backend id to run this schedule (default: the workflow's, then
        /// the workspace's agent).
        #[arg(long)]
        agent: Option<String>,
        /// Wake the machine from suspend so this run fires on time. Requires
        /// `warren timer wake-sync` (sudo) to (re)build the RTC-wake unit.
        /// Only wakes from suspend — not a full power-off.
        #[arg(long)]
        wake: bool,
    },
    List {
        workspace: String,
    },
    /// Toggle the wake-from-suspend flag on an existing schedule.
    Wake {
        workspace: String,
        id: String,
        /// `on` or `off`.
        state: String,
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
enum IntegrationCmd {
    /// List the workspace's integrations with kind + live health.
    List { workspace: String },
    /// Spawn an integration (docker up for a bridge; no-op for direct) and
    /// (re)derive its `.mcp.json` wiring from the manifest.
    Up { workspace: String, id: String },
    /// Stop a bridge integration.
    Down { workspace: String, id: String },
    /// Restart a bridge integration.
    Restart { workspace: String, id: String },
    /// Suspend a bridge (docker compose stop) without removing its container, so
    /// its live session survives for a cheap `start`. No-op for a direct one.
    Stop { workspace: String, id: String },
    /// Resume a stopped bridge (docker compose start). No-op for a direct one.
    Start { workspace: String, id: String },
    /// Two-layer health (container liveness + readiness probe) for one integration.
    Status { workspace: String, id: String },
    /// Regenerate `.mcp.json` `warrenServers` from every integration manifest.
    Sync { workspace: String },
}

#[derive(Subcommand)]
enum TimerCmd {
    /// Write + enable the systemd user timer (fires `warren tick` every minute).
    Install {
        /// Tick interval in seconds (default 60).
        #[arg(long, default_value_t = 60)]
        interval: u64,
        /// Also run `loginctl enable-linger` so ticks fire while logged out.
        #[arg(long)]
        linger: bool,
    },
    /// Disable + remove the systemd user timer (and any RTC-wake units).
    Uninstall,
    /// Show the timer's status + next fire time.
    Status,
    /// (Re)build the system RTC-wake timer from all `wake`-flagged schedules so
    /// the machine wakes from suspend in time. Needs sudo (writes a system
    /// unit). Run after adding/removing/toggling a wake schedule.
    WakeSync,
}

fn engine(cli: &Cli) -> Result<Engine> {
    Ok(match &cli.home {
        Some(h) => Engine::open(h)?,
        None => Engine::open_default()?,
    })
}

/// Raw `main`-branch URLs of the install/uninstall scripts, used when `warren
/// update` runs outside a source checkout (the two-curl flow from the README).
const UNINSTALL_URL: &str = "https://raw.githubusercontent.com/Rfluid/warren/main/uninstall.sh";
const INSTALL_URL: &str = "https://raw.githubusercontent.com/Rfluid/warren/main/install.sh";

/// `warren update` — re-run the uninstall + install scripts in the current dir.
///
/// In a warren source checkout (cwd has `install.sh`, `uninstall.sh`, and a
/// `Cargo.toml`) this runs the local scripts, mirroring `just update`:
/// `./uninstall.sh` then `./install.sh`, which rebuilds from source. Anywhere
/// else it streams the scripts from GitHub (`curl … | bash`), the README's
/// two-curl flow. Either way, `args` are forwarded to both scripts so a
/// `--components <subset>` selection narrows the uninstall as well as the
/// install; `uninstall.sh` ignores install-only flags (`--mode`/`--branch`/
/// `--version`) it doesn't understand.
fn update(args: Vec<String>) -> Result<()> {
    use std::process::Command as Proc;

    let cwd = std::env::current_dir()?;
    let in_checkout = cwd.join("install.sh").is_file()
        && cwd.join("uninstall.sh").is_file()
        && cwd.join("Cargo.toml").is_file();

    if in_checkout {
        println!(
            "warren update: source checkout detected — running ./uninstall.sh then ./install.sh"
        );
        run(Proc::new("bash")
            .arg("./uninstall.sh")
            .args(&args)
            .current_dir(&cwd))?;
        run(Proc::new("bash")
            .arg("./install.sh")
            .args(&args)
            .current_dir(&cwd))?;
    } else {
        println!("warren update: fetching install scripts from GitHub…");
        curl_bash(UNINSTALL_URL, &args, &cwd)?;
        curl_bash(INSTALL_URL, &args, &cwd)?;
    }
    println!("✔ warren update complete.");
    Ok(())
}

/// Stream a script from `url` into bash, forwarding `args` to it, run in `cwd`.
/// `$0` is the URL and `$@` the forwarded args, so the piped script (install.sh)
/// sees them as its own positional arguments.
fn curl_bash(url: &str, args: &[String], cwd: &std::path::Path) -> Result<()> {
    let mut cmd = std::process::Command::new("bash");
    cmd.arg("-c")
        .arg(r#"curl -fsSL "$0" | bash -s -- "$@""#)
        .arg(url)
        .args(args)
        .current_dir(cwd);
    run(&mut cmd)
}

/// Run a child to completion, mapping a non-zero exit to an error.
fn run(cmd: &mut std::process::Command) -> Result<()> {
    let status = cmd
        .status()
        .map_err(|e| anyhow::anyhow!("failed to run {:?}: {e}", cmd.get_program()))?;
    if !status.success() {
        anyhow::bail!("`{:?}` exited with {status}", cmd.get_program());
    }
    Ok(())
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

/// The systemd user unit basenames warren installs.
const TIMER_UNIT: &str = "warren-tick.timer";
const SERVICE_UNIT: &str = "warren-tick.service";

/// `~/.config/systemd/user` — where user units live (honors `$XDG_CONFIG_HOME`).
fn systemd_user_dir() -> Result<std::path::PathBuf> {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
    Ok(base.join("systemd").join("user"))
}

/// Run `systemctl --user <args>`, surfacing a clear error if the user manager
/// isn't reachable (e.g. headless ssh without lingering).
fn systemctl(args: &[&str]) -> Result<()> {
    use std::process::Command as Proc;
    let status = Proc::new("systemctl")
        .arg("--user")
        .args(args)
        .status()
        .map_err(|e| anyhow::anyhow!("could not run systemctl (--user): {e}"))?;
    if !status.success() {
        anyhow::bail!("systemctl --user {} failed", args.join(" "));
    }
    Ok(())
}

/// The system RTC-wake unit basenames. These live in `/etc/systemd/system`
/// (not `--user`) because `WakeSystem=true` programs the hardware RTC alarm,
/// which only the system manager (root) can do.
const WAKE_TIMER_UNIT: &str = "warren-wake.timer";
const WAKE_SERVICE_UNIT: &str = "warren-wake.service";
const SYSTEM_UNIT_DIR: &str = "/etc/systemd/system";

/// Convert a standard 5-field cron expression to a systemd `OnCalendar=` value.
/// Handles the common cases: `M H * * *` → `*-*-* H:M:00 UTC`,
/// `*/N * * * *` → `*:0/N:00`. Falls back to minutely for unsupported patterns.
fn on_calendar(spec: &ScheduleSpec) -> String {
    let fields: Vec<&str> = spec.expr.split_whitespace().collect();
    if fields.len() != 5 {
        return "*-*-* *:*:00".into();
    }
    let (min, hour, _dom, _month, dow) = (fields[0], fields[1], fields[2], fields[3], fields[4]);

    // Every N minutes: "*/N * * * *"
    if let Some(n) = min.strip_prefix("*/") {
        if hour == "*" {
            return format!("*:0/{n}:00");
        }
    }

    // Exact minute + exact hour (daily or specific weekday): "M H * * [*|DOW]"
    if let (Ok(m), Ok(h)) = (min.parse::<u8>(), hour.parse::<u8>()) {
        let time = format!("{h:02}:{m:02}:00 UTC");
        if dow == "*" {
            return format!("*-*-* {time}");
        }
        let day_names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        if let Ok(d) = dow.parse::<usize>() {
            if d < 7 {
                return format!("{} *-*-* {}", day_names[d], time);
            }
        }
    }

    // Fallback: every minute (harmless over-wake, user has a complex expression)
    "*-*-* *:*:00".into()
}

/// Install / remove / inspect the systemd user timer that drives `warren tick`,
/// plus the system RTC-wake timer that wakes the box from suspend for
/// `wake`-flagged schedules. A single tick timer ticks *every* workspace, so
/// schedules added later are covered without re-running install. We bake the
/// installer's `PATH`/`SHELL` (and `WARREN_HOME` when overridden) into the
/// service so the detached `claude`/`tmux` the tick spawns resolve exactly as
/// they do in the user's terminal.
fn timer(eng: &Engine, home_override: Option<&str>, c: TimerCmd) -> Result<()> {
    use std::process::Command as Proc;
    match c {
        TimerCmd::Install { interval, linger } => {
            let dir = systemd_user_dir()?;
            std::fs::create_dir_all(&dir)?;

            let exe = std::env::current_exe()?;
            let exe = exe.to_string_lossy();
            let path = std::env::var("PATH").unwrap_or_default();
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());

            // Carry the home override forward: explicit --home wins, else an
            // ambient WARREN_HOME, else the service uses the default (~/.warren).
            let home = home_override
                .map(str::to_string)
                .or_else(|| std::env::var("WARREN_HOME").ok());
            let home_env = match &home {
                Some(h) => format!("Environment=WARREN_HOME={h}\n"),
                None => String::new(),
            };

            let service = format!(
                "[Unit]\n\
                 Description=Warren — fire due schedules across all workspaces\n\
                 \n\
                 [Service]\n\
                 Type=oneshot\n\
                 Environment=PATH={path}\n\
                 Environment=SHELL={shell}\n\
                 {home_env}\
                 ExecStart={exe} tick\n"
            );
            let timer = format!(
                "[Unit]\n\
                 Description=Warren scheduler tick (every {interval}s)\n\
                 \n\
                 [Timer]\n\
                 OnBootSec=30s\n\
                 OnUnitActiveSec={interval}s\n\
                 Persistent=true\n\
                 \n\
                 [Install]\n\
                 WantedBy=timers.target\n"
            );

            std::fs::write(dir.join(SERVICE_UNIT), service)?;
            std::fs::write(dir.join(TIMER_UNIT), timer)?;

            systemctl(&["daemon-reload"])?;
            systemctl(&["enable", "--now", TIMER_UNIT])?;

            println!("installed {TIMER_UNIT} — ticking every {interval}s");
            println!("  units:  {}", dir.display());
            println!("  status: warren timer status");

            let user = std::env::var("USER").unwrap_or_default();
            if linger {
                // Self-linger needs no root (logind polkit allows your own user).
                let ok = Proc::new("loginctl")
                    .args(["enable-linger", &user])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if ok {
                    println!("  linger: enabled — ticks fire while logged out");
                } else {
                    println!("  linger: FAILED — run `loginctl enable-linger {user}` manually");
                }
            } else {
                println!(
                    "  note:   for ticks while logged out, run `warren timer install --linger` \
                     (or `loginctl enable-linger {user}`)"
                );
            }

            // Arm the RTC-wake timer if any schedule wants the box woken.
            wake_sync(eng)?;
            Ok(())
        }
        TimerCmd::Uninstall => {
            // Best-effort disable; ignore failure if it was never enabled.
            let _ = Proc::new("systemctl")
                .args(["--user", "disable", "--now", TIMER_UNIT])
                .status();
            let dir = systemd_user_dir()?;
            for unit in [TIMER_UNIT, SERVICE_UNIT] {
                let p = dir.join(unit);
                if p.exists() {
                    std::fs::remove_file(&p)?;
                }
            }
            systemctl(&["daemon-reload"])?;
            println!("removed {TIMER_UNIT} + {SERVICE_UNIT}");
            // Tear down the system wake units too (best-effort, needs sudo).
            remove_wake_units();
            Ok(())
        }
        TimerCmd::Status => {
            // Show the timer + the next scheduled fire; non-fatal if absent.
            let _ = Proc::new("systemctl")
                .args(["--user", "--no-pager", "status", TIMER_UNIT])
                .status();
            let _ = Proc::new("systemctl")
                .args(["--user", "--no-pager", "list-timers", TIMER_UNIT])
                .status();
            let _ = Proc::new("systemctl")
                .args(["--no-pager", "list-timers", WAKE_TIMER_UNIT])
                .status();
            Ok(())
        }
        TimerCmd::WakeSync => wake_sync(eng),
    }
}

/// (Re)build the system RTC-wake timer from every enabled `wake` schedule across
/// all workspaces. With no wake schedules, the units are removed. Programming
/// the RTC alarm needs root, so this shells out to `sudo`.
fn wake_sync(eng: &Engine) -> Result<()> {
    // Collect every enabled, wake-flagged schedule across all workspaces.
    let mut cals: Vec<(String, String)> = Vec::new();
    for ws in eng.list_workspaces() {
        for s in eng.list_schedules(&ws.id).unwrap_or_default() {
            if s.enabled && s.wake {
                cals.push((s.name.clone(), on_calendar(&s.spec)));
            }
        }
    }

    if cals.is_empty() {
        remove_wake_units();
        println!("no wake schedules — removed {WAKE_TIMER_UNIT} (if present)");
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    let exe = exe.to_string_lossy();
    let on_calendar_lines: String = cals
        .iter()
        .map(|(name, cal)| format!("OnCalendar={cal}\n# ^ {name}\n"))
        .collect();

    // The service just holds the machine awake long enough for the user tick
    // (<= its interval) to notice the now-due schedule and launch it. It does
    // NOT run `warren tick` itself — that runs as the user via the user timer,
    // with the right HOME and environment.
    let service = format!(
        "[Unit]\n\
         Description=Warren RTC-wake hold ({exe})\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         ExecStart=/usr/bin/systemd-inhibit --what=sleep --why=\"warren wake hold\" /bin/sleep 150\n"
    );
    let timer = format!(
        "[Unit]\n\
         Description=Warren RTC wake for scheduled runs\n\
         \n\
         [Timer]\n\
         {on_calendar_lines}\
         WakeSystem=true\n\
         Persistent=false\n\
         \n\
         [Install]\n\
         WantedBy=timers.target\n"
    );

    // Stage the units in a temp dir, then install + enable them as root in one
    // sudo call (so the user is prompted at most once).
    let tmp = std::env::temp_dir().join(format!("warren-wake-{}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let svc_tmp = tmp.join(WAKE_SERVICE_UNIT);
    let tmr_tmp = tmp.join(WAKE_TIMER_UNIT);
    std::fs::write(&svc_tmp, service)?;
    std::fs::write(&tmr_tmp, timer)?;

    let script = format!(
        "install -m 0644 '{svc}' '{dir}/{svc_name}' && \
         install -m 0644 '{tmr}' '{dir}/{tmr_name}' && \
         systemctl daemon-reload && \
         systemctl enable --now '{tmr_name}'",
        svc = svc_tmp.display(),
        tmr = tmr_tmp.display(),
        dir = SYSTEM_UNIT_DIR,
        svc_name = WAKE_SERVICE_UNIT,
        tmr_name = WAKE_TIMER_UNIT,
    );
    let status = std::process::Command::new("sudo")
        .args(["sh", "-c", &script])
        .status()
        .map_err(|e| {
            anyhow::anyhow!("could not run sudo (needed to write {SYSTEM_UNIT_DIR}): {e}")
        })?;
    let _ = std::fs::remove_dir_all(&tmp);
    if !status.success() {
        anyhow::bail!("failed to install {WAKE_TIMER_UNIT} (sudo step returned non-zero)");
    }

    println!("armed {WAKE_TIMER_UNIT} — {} wake schedule(s):", cals.len());
    for (name, cal) in &cals {
        println!("  {cal}  ({name})");
    }
    println!("  note: wakes from SUSPEND only — a full power-off needs BIOS RTC / Wake-on-LAN");
    Ok(())
}

/// Disable + delete the system RTC-wake units (best-effort, needs sudo).
/// No-op (no sudo prompt) when the units aren't installed — `/etc/systemd/system`
/// is world-readable, so we can check without elevation.
fn remove_wake_units() {
    let installed = std::path::Path::new(SYSTEM_UNIT_DIR)
        .join(WAKE_TIMER_UNIT)
        .exists()
        || std::path::Path::new(SYSTEM_UNIT_DIR)
            .join(WAKE_SERVICE_UNIT)
            .exists();
    if !installed {
        return;
    }
    let script = format!(
        "systemctl disable --now '{tmr}' 2>/dev/null; \
         rm -f '{dir}/{tmr}' '{dir}/{svc}'; \
         systemctl daemon-reload",
        tmr = WAKE_TIMER_UNIT,
        svc = WAKE_SERVICE_UNIT,
        dir = SYSTEM_UNIT_DIR,
    );
    let _ = std::process::Command::new("sudo")
        .args(["sh", "-c", &script])
        .status();
}

fn session(eng: &Engine, c: SessionCmd) -> Result<()> {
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

fn workspace(eng: &mut Engine, c: WorkspaceCmd) -> Result<()> {
    match c {
        WorkspaceCmd::Add(a) => {
            let name = a.name.clone().unwrap_or_else(|| a.id.clone());
            let ws = eng.add_workspace(&a.id, &name, &a.path, a.agent.as_deref(), a.remote)?;
            println!("added workspace '{}' at {}", ws.id, ws.repo_path);
            println!("scaffolded + committed. Wrap an upstream MCP server with `warren mcp add`.");
        }
        WorkspaceCmd::List => {
            let list = eng.list_workspaces();
            if list.is_empty() {
                println!("no workspaces — add one with `warren workspace add`");
            }
            for w in list {
                println!(
                    "{:<12} {:<20} agent={:<12} sensors={} {}",
                    w.id,
                    w.display_name,
                    w.agent_ref.as_deref().unwrap_or("default"),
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

fn agent(eng: &mut Engine, c: AgentCmd) -> Result<()> {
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

// Sensor surface commented out for now — see audit task
// 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
// fn sensor(eng: &mut Engine, c: SensorCmd) -> Result<()> {
//     match c {
//         SensorCmd::Add {
//             workspace,
//             kind,
//             scope_key,
//         } => {
//             let k = SensorKind::parse(&kind)
//                 .ok_or_else(|| anyhow::anyhow!("unknown sensor kind: {kind}"))?;
//             eng.bind_sensor(&workspace, k, serde_json::json!({ "scope_key": scope_key }))?;
//             println!("bound {kind} sensor scoped to '{scope_key}' on '{workspace}'");
//         }
//         SensorCmd::List { workspace } => {
//             let w = eng.get_workspace(&workspace)?;
//             if w.sensors.is_empty() {
//                 println!("no sensors bound — warren observes nothing here");
//             }
//             for s in &w.sensors {
//                 println!("{:<10} {}", s.kind.as_str(), s.scope);
//             }
//         }
//     }
//     Ok(())
// }

fn mcp(eng: &mut Engine, c: McpCmd) -> Result<()> {
    match c {
        McpCmd::Add {
            workspace,
            id,
            command,
            args,
            env,
        } => {
            let mut envs = BTreeMap::new();
            for kv in env {
                let (k, v) = kv
                    .split_once('=')
                    .ok_or_else(|| anyhow::anyhow!("--env wants KEY=VALUE, got '{kv}'"))?;
                envs.insert(k.to_string(), v.to_string());
            }
            eng.add_mcp_server(
                &workspace,
                McpServer {
                    id: id.clone(),
                    command,
                    args,
                    env: envs,
                    wrap: WrapPolicy::default(),
                    cwd: None,
                },
            )?;
            println!("registered mcp server '{id}' on '{workspace}' (.mcp.json regenerated)");
            println!("next: classify outward tools with `warren mcp wrap {workspace} {id} --approval-tool <tool>`");
        }
        McpCmd::Wrap {
            workspace,
            id,
            approval_tool,
            scope,
        } => {
            let scope = match scope {
                Some(s) => serde_json::from_str(&s)
                    .map_err(|e| anyhow::anyhow!("--scope must be JSON: {e}"))?,
                None => serde_json::Value::Null,
            };
            eng.set_mcp_wrap(
                &workspace,
                &id,
                WrapPolicy {
                    approval_tools: approval_tool,
                    read_tools: warren_types::ReadTools::Rest,
                    scope,
                },
            )?;
            println!("updated wrap policy for '{id}'");
        }
        McpCmd::List { workspace } => {
            let servers = eng.list_mcp_servers(&workspace)?;
            if servers.is_empty() {
                println!("no mcp servers — add one with `warren mcp add`");
            }
            for s in servers {
                println!(
                    "{:<12} cmd={:<20} gated=[{}] scope={}",
                    s.id,
                    s.command,
                    s.wrap.approval_tools.join(","),
                    if s.wrap.scope.is_null() {
                        "none"
                    } else {
                        "set"
                    }
                );
            }
        }
        McpCmd::Remove { workspace, id } => {
            eng.remove_mcp_server(&workspace, &id)?;
            println!("removed mcp server '{id}' (.mcp.json regenerated)");
        }
    }
    Ok(())
}

fn doctor(eng: &Engine, c: DoctorCmd) -> Result<()> {
    match c {
        DoctorCmd::Check { workspace } => {
            let report = eng.doctor(&workspace)?;
            let (mut warns, mut fails) = (0, 0);
            for c in &report.checks {
                let mark = match c.status {
                    warren_types::CheckStatus::Ok => "✔",
                    warren_types::CheckStatus::Warn => {
                        warns += 1;
                        "⚠"
                    }
                    warren_types::CheckStatus::Fail => {
                        fails += 1;
                        "✖"
                    }
                };
                let tag = match &c.fix {
                    warren_types::Fix::Deterministic => "  [fix]",
                    warren_types::Fix::AgentPrompt(_) => "  [agent]",
                    warren_types::Fix::None => "",
                };
                println!("{mark} {:<34} {}{tag}", c.id, c.detail);
                if let warren_types::Fix::AgentPrompt(p) = &c.fix {
                    println!("    prompt: {p}");
                }
            }
            println!("\n{fails} error(s), {warns} warning(s)");
            if report.has_failures() {
                anyhow::bail!("workspace has failing checks");
            }
        }
        DoctorCmd::Fix { workspace, check } => {
            let msg = eng.doctor_fix(&workspace, &check)?;
            println!("{msg}");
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

fn feed(eng: &Engine, c: FeedCmd) -> Result<()> {
    match c {
        FeedCmd::Post {
            workspace,
            title,
            body,
            source,
            tags,
        } => {
            let b = eng.create_brief(&workspace, &title, &body, &source, tags)?;
            println!("posted brief {} — {}", b.id, b.title);
        }
        FeedCmd::List {
            workspace,
            unread,
            limit,
            offset,
        } => {
            let (briefs, total) = eng.list_briefs_page(&workspace, unread, limit, offset)?;
            if briefs.is_empty() {
                println!("no briefs");
            }
            for b in &briefs {
                let mark = if b.read_at.is_some() { " " } else { "●" };
                let tags = if b.tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", b.tags.join(","))
                };
                println!("{mark} {:<14} {}{tags}", b.id, b.title);
            }
            print_page_footer(briefs.len(), total, offset);
        }
        FeedCmd::Show { workspace, id } => {
            let b = eng.get_brief(&workspace, &id)?;
            println!("{}", serde_json::to_string_pretty(&b)?);
        }
        FeedCmd::Read {
            workspace,
            id,
            unread,
        } => {
            let b = eng.set_brief_read(&workspace, &id, !unread)?;
            println!(
                "brief {} → {}",
                b.id,
                if b.read_at.is_some() {
                    "read"
                } else {
                    "unread"
                }
            );
        }
        FeedCmd::Remove { workspace, id } => {
            eng.delete_brief(&workspace, &id)?;
            println!("deleted brief {id}");
        }
    }
    Ok(())
}

fn queue(eng: &Engine, c: QueueCmd) -> Result<()> {
    match c {
        QueueCmd::List {
            workspace,
            all,
            limit,
            offset,
        } => {
            let (items, total) = eng.list_approvals_page(&workspace, !all, limit, offset)?;
            if items.is_empty() {
                println!("queue empty");
            }
            for a in &items {
                println!(
                    "{:<14} {:<16} {:<10} {}",
                    a.id,
                    a.actuator,
                    format!("{:?}", a.state),
                    a.draft.as_deref().unwrap_or("")
                );
            }
            print_page_footer(items.len(), total, offset);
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
        QueueCmd::Edit {
            workspace,
            id,
            draft,
            payload,
            reason,
        } => {
            let payload = payload
                .map(|p| serde_json::from_str(&p))
                .transpose()
                .map_err(|e| anyhow::anyhow!("invalid --payload JSON: {e}"))?;
            let a = eng.edit_approval(&workspace, &id, draft, payload, reason)?;
            println!("edited {} (still {:?})", a.id, a.state);
        }
        QueueCmd::Approve {
            workspace,
            id,
            draft,
        } => {
            let result = eng.approve(&workspace, &id, draft)?;
            println!("approved {id} → {result}");
        }
        QueueCmd::Reject {
            workspace,
            id,
            feedback,
        } => {
            eng.reject(&workspace, &id, feedback)?;
            println!("rejected {id}");
        }
    }
    Ok(())
}

fn workflow(eng: &Engine, c: WorkflowCmd) -> Result<()> {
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

fn schedule(eng: &Engine, c: ScheduleCmd) -> Result<()> {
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

fn integration(eng: &Engine, c: IntegrationCmd) -> Result<()> {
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

/// Print a one-line pagination footer when the page doesn't cover the full set.
fn print_page_footer(shown: usize, total: i64, offset: i64) {
    let shown = shown as i64;
    if shown == 0 {
        return;
    }
    let from = offset + 1;
    let to = offset + shown;
    if from > 1 || to < total {
        let next = offset + shown;
        let hint = if to < total {
            format!(" — next: --offset {next}")
        } else {
            String::new()
        };
        println!("[{from}-{to} of {total}]{hint}");
    }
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
