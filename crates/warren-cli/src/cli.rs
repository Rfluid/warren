//! Clap argument / command definitions for the `warren` CLI.

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "warren",
    version,
    about = "Local-first agent orchestrator with human-in-the-loop gates"
)]
pub(crate) struct Cli {
    /// Override the warren home dir ($WARREN_HOME, else ~/.warren).
    #[arg(long, global = true)]
    pub(crate) home: Option<String>,

    #[command(subcommand)]
    pub(crate) cmd: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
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
pub(crate) enum SessionCmd {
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
pub(crate) enum WorkspaceCmd {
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
pub(crate) struct WorkspaceAdd {
    /// Stable id, e.g. "work".
    pub(crate) id: String,
    /// Folder to use as the workspace repo.
    pub(crate) path: String,
    /// Agent backend id to run (defaults to the registry's default agent).
    #[arg(long)]
    pub(crate) agent: Option<String>,
    /// Human-readable name (defaults to the id).
    #[arg(long)]
    pub(crate) name: Option<String>,
    /// Optional git remote to auto-push to.
    #[arg(long)]
    pub(crate) remote: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum AgentCmd {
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
pub(crate) enum McpCmd {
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
pub(crate) enum DoctorCmd {
    /// Run all checks (exit non-zero if any fail).
    Check { workspace: String },
    /// Apply a deterministic fix by check id.
    Fix { workspace: String, check: String },
}

#[derive(Subcommand)]
pub(crate) enum TaskCmd {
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
pub(crate) enum FeedCmd {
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
    /// Revise a brief in place (title / body / source / tags). Omitted
    /// fields are left untouched.
    Edit {
        workspace: String,
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        body: Option<String>,
        #[arg(long)]
        source: Option<String>,
        /// Replace all tags (repeatable). Omit the flag entirely to leave
        /// tags untouched.
        #[arg(long = "tag")]
        tags: Option<Vec<String>>,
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
pub(crate) enum QueueCmd {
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
pub(crate) enum WorkflowCmd {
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
pub(crate) enum ScheduleCmd {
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
pub(crate) enum SyncCmd {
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
pub(crate) enum IntegrationCmd {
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
pub(crate) enum TimerCmd {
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
