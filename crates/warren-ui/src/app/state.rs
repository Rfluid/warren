//! App state + actions — the GPUI-agnostic core of the desktop UI.
//!
//! This is the one place that owns a [`warren_core::Engine`] and the only place
//! that mutates anything. The GPUI views ([`crate::app`]) hold an [`AppState`]
//! plus the `TextInput` entities that own the typed text; on a click the view
//! reads that text and calls an action method here. Keeping all engine wiring in
//! one GPUI-free module means the thin-client contract holds by construction and
//! this logic reviews on its own.
//!
//! Every action funnels through [`AppState::act`]: run the engine call, record a
//! one-line outcome in [`AppState::status`] for the status bar, then reload the
//! selected workspace so the next render reflects reality.

use std::collections::{BTreeMap, HashMap, HashSet};

use warren_core::Engine;
use warren_types::{
    Agent, AgentKind, ApprovalRequest, ApprovalState, Brief, CustomLaunch, DoctorReport,
    IntegrationHealth, McpServer, PromptDelivery, Schedule, ScheduleSpec, SensorBinding,
    SensorKind, Task, TaskState, Workflow, Workspace, WrapPolicy,
};

/// Which main pane is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Approvals,
    Tasks,
    Feed,
    Workflows,
    Schedules,
    Mcp,
    Integrations,
    Doctor,
    // Kept (with render fns + match arms) but unreachable: dropped from `ALL` while
    // the sensor surface is commented out. See audit task
    // 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
    #[allow(dead_code)]
    Sensors,
    Health,
    Agents,
}

impl Pane {
    pub const ALL: [Pane; 10] = [
        Pane::Approvals,
        Pane::Tasks,
        Pane::Feed,
        Pane::Workflows,
        Pane::Schedules,
        Pane::Mcp,
        Pane::Integrations,
        Pane::Doctor,
        // Sensors tab hidden for now — sensor surface commented out. See audit task
        // 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
        // Pane::Sensors,
        Pane::Health,
        Pane::Agents,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Pane::Approvals => "Approvals",
            Pane::Tasks => "Tasks",
            Pane::Feed => "Feed",
            Pane::Workflows => "Workflows",
            Pane::Schedules => "Schedules",
            Pane::Mcp => "MCP servers",
            Pane::Integrations => "Integrations",
            Pane::Doctor => "Doctor",
            Pane::Sensors => "Sensors",
            Pane::Health => "Sync",
            Pane::Agents => "Agents",
        }
    }
}

/// Read/unread filter for the Feed pane. Paired with the shared status-filter
/// row, where `None` means "All".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedReadFilter {
    Read,
    Unread,
}

/// Lifecycle operations on an integration (the Integrations pane buttons).
/// `Status` just re-probes; the rest drive `warren-core`'s integration lifecycle
/// (a docker compose for a `bridge`, a no-op for a `direct` integration).
///
/// Two axes: `Up`/`Down` create vs. remove the container; `Start`/`Stop` resume
/// vs. suspend it without losing the bridge's live session — a cheaper pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleOp {
    Up,
    Down,
    Start,
    Stop,
    Restart,
    Status,
}

impl LifecycleOp {
    /// Stable lowercase token, for element ids and status copy.
    pub fn slug(self) -> &'static str {
        match self {
            LifecycleOp::Up => "up",
            LifecycleOp::Down => "down",
            LifecycleOp::Start => "start",
            LifecycleOp::Stop => "stop",
            LifecycleOp::Restart => "restart",
            LifecycleOp::Status => "status",
        }
    }
}

/// Frequency presets for the schedule builder. Each maps to a 5-field cron
/// expression so a user never has to write crontab syntax by hand. `Custom`
/// falls back to the raw expression typed in the cron text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CronMode {
    Minutes,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Custom,
}

/// A numeric knob in the builder, so a single stepper helper can drive any of
/// them (the bounds live in [`CronBuilder::bounds`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CronField {
    Interval,
    Minute,
    Hour,
    Dom,
}

/// The schedule builder's working state: a frequency mode plus the knobs that
/// mode reads. [`CronBuilder::to_cron`] renders the active fields into a 5-field
/// cron expression; [`CronBuilder::describe`] renders them into plain English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronBuilder {
    pub mode: CronMode,
    /// Minutes mode: fire every N minutes (1–59).
    pub interval: u32,
    /// Minute-of-hour (0–59) for hourly/daily/weekly/monthly.
    pub minute: u32,
    /// Hour-of-day, UTC (0–23) for daily/weekly/monthly.
    pub hour: u32,
    /// Weekly mode: days to fire on, `0`=Sun … `6`=Sat (empty = every day).
    pub weekdays: Vec<u32>,
    /// Monthly mode: day-of-month (1–31).
    pub dom: u32,
}

impl Default for CronBuilder {
    fn default() -> Self {
        Self {
            mode: CronMode::Daily,
            interval: 15,
            minute: 0,
            hour: 9,
            weekdays: vec![1, 2, 3, 4, 5],
            dom: 1,
        }
    }
}

impl CronBuilder {
    /// Inclusive `(lo, hi)` range for a numeric field.
    pub fn bounds(field: CronField) -> (u32, u32) {
        match field {
            CronField::Interval => (1, 59),
            CronField::Minute => (0, 59),
            CronField::Hour => (0, 23),
            CronField::Dom => (1, 31),
        }
    }

    pub fn value(&self, field: CronField) -> u32 {
        match field {
            CronField::Interval => self.interval,
            CronField::Minute => self.minute,
            CronField::Hour => self.hour,
            CronField::Dom => self.dom,
        }
    }

    /// Nudge a field by `delta`, clamped to its bounds.
    pub fn adjust(&mut self, field: CronField, delta: i64) {
        let (lo, hi) = Self::bounds(field);
        let next = (self.value(field) as i64 + delta).clamp(lo as i64, hi as i64) as u32;
        match field {
            CronField::Interval => self.interval = next,
            CronField::Minute => self.minute = next,
            CronField::Hour => self.hour = next,
            CronField::Dom => self.dom = next,
        }
    }

    /// Comma-separated, sorted, de-duplicated day-of-week field (`*` if empty).
    fn dow_field(&self) -> String {
        if self.weekdays.is_empty() {
            return "*".into();
        }
        let mut d = self.weekdays.clone();
        d.sort_unstable();
        d.dedup();
        d.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
    }

    /// Render the active mode to a 5-field cron expression (min hour dom mon dow).
    /// `Custom` returns empty — the raw text field is authoritative there.
    pub fn to_cron(&self) -> String {
        match self.mode {
            CronMode::Minutes => format!("*/{} * * * *", self.interval),
            CronMode::Hourly => format!("{} * * * *", self.minute),
            CronMode::Daily => format!("{} {} * * *", self.minute, self.hour),
            CronMode::Weekly => format!("{} {} * * {}", self.minute, self.hour, self.dow_field()),
            CronMode::Monthly => format!("{} {} {} * *", self.minute, self.hour, self.dom),
            CronMode::Custom => String::new(),
        }
    }

    /// A plain-English summary of the active mode (no cron literacy required).
    pub fn describe(&self) -> String {
        match self.mode {
            CronMode::Minutes if self.interval == 1 => "Every minute".into(),
            CronMode::Minutes => format!("Every {} minutes", self.interval),
            CronMode::Hourly => format!("Every hour at :{:02}", self.minute),
            CronMode::Daily => format!("Every day at {:02}:{:02} UTC", self.hour, self.minute),
            CronMode::Weekly => format!(
                "{} at {:02}:{:02} UTC",
                weekday_phrase(&self.weekdays),
                self.hour,
                self.minute
            ),
            CronMode::Monthly => format!(
                "Day {} of every month at {:02}:{:02} UTC",
                self.dom, self.hour, self.minute
            ),
            CronMode::Custom => "Custom expression".into(),
        }
    }
}

/// Render a weekday set as "every day", a single name, or a comma-list.
/// Indices are `0`=Sun … `6`=Sat.
fn weekday_phrase(days: &[u32]) -> String {
    const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    if days.is_empty() || days.len() == 7 {
        return "Every day".into();
    }
    let mut d = days.to_vec();
    d.sort_unstable();
    d.dedup();
    d.iter()
        .filter_map(|&i| NAMES.get(i as usize).copied())
        .collect::<Vec<_>>()
        .join(", ")
}

/// All UI state. Owns the engine; mutated only through the action methods. Text
/// for forms lives in the view's `TextInput` entities and arrives as arguments.
pub struct AppState {
    engine: Engine,

    pub workspaces: Vec<Workspace>,
    pub selected: Option<String>,
    pub pane: Pane,

    /// All registered agent backends.
    pub agents: Vec<Agent>,
    /// Agent id chosen in the add-workspace form (defaults to the default agent).
    pub ws_form_agent: Option<String>,
    /// Whether the add-agent form is open.
    pub agent_form_open: bool,
    /// Agent kind chosen in the add-agent form.
    pub agent_form_kind: AgentKind,
    /// Custom-agent launch knobs (used when the chosen/edited kind is Custom).
    pub agent_form_interactive: bool,
    pub agent_form_prompt: PromptDelivery,

    // Snapshot of the selected workspace (reloaded on every action).
    pub approvals: Vec<ApprovalRequest>,
    /// Status filter for the Approvals pane (empty = every state); multi-select,
    /// the union of the chosen states. Defaults to Pending so the queue opens on
    /// what is waiting on you.
    pub approval_status_filter: Vec<ApprovalState>,
    pub tasks: Vec<Task>,
    /// Task ids whose detail is shown in full (default: truncated with a
    /// "…more" toggle). Keyed by id so the choice survives reloads.
    pub expanded_tasks: HashSet<String>,
    /// Status filter for the Tasks pane (empty = every state); multi-select.
    pub task_status_filter: Vec<TaskState>,
    /// Feed briefs for the selected workspace (newest first).
    pub briefs: Vec<Brief>,
    /// Brief ids whose body is shown in full (default: truncated + toggle).
    pub expanded_briefs: HashSet<String>,
    /// Brief id awaiting a remove confirmation (two-step trash button).
    pub confirm_remove_brief: Option<String>,
    /// Read/unread filter for the Feed pane (empty = show every brief);
    /// multi-select.
    pub feed_read_filter: Vec<FeedReadFilter>,
    pub schedules: Vec<Schedule>,
    pub workflows: Vec<Workflow>,
    /// Workflow ids whose prompt is shown in full (default: truncated + toggle).
    pub expanded_workflows: HashSet<String>,
    /// Markdown blocks currently shown as source instead of rendered preview.
    /// Keys are namespaced by surface (`task:<id>`, `brief:<id>`, ...).
    pub raw_markdown: HashSet<String>,
    /// Diagram blocks currently shown as source code instead of preview.
    pub raw_markdown_diagrams: HashSet<String>,
    pub sensors: Vec<SensorBinding>,
    /// Wrapped upstream MCP servers (the proxy gate) for the selected workspace.
    pub mcp_servers: Vec<McpServer>,
    /// Last integration health probe for the selected workspace. Populated
    /// lazily (on opening the Integrations pane / after a lifecycle op), since a
    /// probe shells out to `docker compose ps` + a localhost GET. Cleared on
    /// workspace switch.
    pub integration_health: Vec<IntegrationHealth>,
    /// Last doctor run for the selected workspace (None until "Run doctor").
    pub doctor_report: Option<DoctorReport>,

    // Lightweight form/visibility toggles (the typed text lives in the view).
    pub workspace_form_open: bool,
    pub task_form_open: bool,
    pub task_checkpoint: bool,
    pub schedule_form_open: bool,
    /// Schedule id awaiting a remove confirmation (the trash button was clicked
    /// once; the row shows confirm/cancel until acted on). None = nothing armed.
    pub confirm_remove_schedule: Option<String>,
    /// Wake-from-suspend toggle for the add-schedule form.
    pub schedule_wake: bool,
    /// Cadence builder for the add-schedule form — lets a non-expert pick a
    /// frequency without writing cron. `Custom` mode uses the raw cron field.
    pub cron_builder: CronBuilder,
    /// Workflow chosen in the add-schedule form (the schedule runs it).
    pub schedule_workflow_id: Option<String>,
    /// Agent override chosen in the add-schedule form (None = the workflow's).
    pub schedule_agent: Option<String>,
    /// Agent override chosen in the add-workflow form (None = the workspace's).
    pub wf_form_agent: Option<String>,
    /// Agent override chosen in the edit-workflow form (None = the workspace's).
    pub edit_wf_agent: Option<String>,
    /// Whether the add-workflow form is open.
    pub workflow_form_open: bool,
    /// Workflow id awaiting a remove confirmation (two-step trash button).
    pub confirm_remove_workflow: Option<String>,
    /// Workflow being edited inline, if any.
    pub editing_workflow_id: Option<String>,
    pub sensor_form_open: bool,
    pub sensor_kind: SensorKind,
    /// Whether the add-MCP-server form is open.
    pub mcp_form_open: bool,
    /// Whether the "Talk to warren" box is expanded (collapsed -> header only).
    #[allow(dead_code)]
    pub agent_box_open: bool,
    /// Approval whose draft is currently open in the shared editor, if any.
    pub editing_draft_id: Option<String>,
    /// Agent currently being edited inline, if any.
    pub editing_agent_id: Option<String>,

    /// True while a manual refresh is in flight — drives the spinner on the
    /// refresh buttons. Set by the view before the async reload, cleared after.
    pub refreshing: bool,

    /// Integration id → the lifecycle op currently running on it. Drives the
    /// per-button spinner on the Integrations pane (set before the op, cleared
    /// after), the same feedback `refreshing` gives the refresh buttons.
    pub inflight_integrations: HashMap<String, LifecycleOp>,

    /// Last action outcome, shown in the status bar.
    pub status: String,
    /// Whether `status` is an error (renders in the danger color).
    pub status_is_error: bool,

    // Sidebar layout (workspace switcher).
    /// Collapsed to a thin strip when true.
    pub sidebar_collapsed: bool,
    /// Width in px when expanded (drag-resizable).
    pub sidebar_width: f32,
    /// True while the user is dragging the resize handle.
    pub sidebar_resizing: bool,
}

impl AppState {
    pub fn new() -> anyhow::Result<Self> {
        let engine = Engine::open_default()?;
        let workspaces = engine.list_workspaces().to_vec();
        let selected = workspaces.first().map(|w| w.id.clone());
        let agents = engine.list_agents().to_vec();
        let ws_form_agent = agents
            .iter()
            .find(|a| a.is_default)
            .or_else(|| agents.first())
            .map(|a| a.id.clone());
        let mut s = AppState {
            engine,
            workspaces,
            selected,
            pane: Pane::Approvals,
            agents,
            ws_form_agent,
            agent_form_open: false,
            agent_form_kind: AgentKind::ClaudeCode,
            agent_form_interactive: true,
            agent_form_prompt: PromptDelivery::Positional,
            approvals: Vec::new(),
            approval_status_filter: vec![ApprovalState::Pending],
            tasks: Vec::new(),
            expanded_tasks: HashSet::new(),
            task_status_filter: Vec::new(),
            briefs: Vec::new(),
            expanded_briefs: HashSet::new(),
            confirm_remove_brief: None,
            feed_read_filter: Vec::new(),
            schedules: Vec::new(),
            workflows: Vec::new(),
            expanded_workflows: HashSet::new(),
            raw_markdown: HashSet::new(),
            raw_markdown_diagrams: HashSet::new(),
            sensors: Vec::new(),
            mcp_servers: Vec::new(),
            integration_health: Vec::new(),
            doctor_report: None,
            workspace_form_open: false,
            task_form_open: false,
            task_checkpoint: false,
            schedule_form_open: false,
            confirm_remove_schedule: None,
            schedule_wake: false,
            cron_builder: CronBuilder::default(),
            schedule_workflow_id: None,
            schedule_agent: None,
            wf_form_agent: None,
            edit_wf_agent: None,
            workflow_form_open: false,
            confirm_remove_workflow: None,
            editing_workflow_id: None,
            sensor_form_open: false,
            sensor_kind: SensorKind::Discord,
            mcp_form_open: false,
            agent_box_open: false,
            editing_draft_id: None,
            editing_agent_id: None,
            refreshing: false,
            inflight_integrations: HashMap::new(),
            status: "Ready.".into(),
            status_is_error: false,
            sidebar_collapsed: false,
            sidebar_width: Self::SIDEBAR_DEFAULT_WIDTH,
            sidebar_resizing: false,
        };
        s.reload();
        Ok(s)
    }

    /// The currently-selected workspace, if any.
    pub fn current(&self) -> Option<&Workspace> {
        let id = self.selected.as_ref()?;
        self.workspaces.iter().find(|w| &w.id == id)
    }

    pub fn has_workspaces(&self) -> bool {
        !self.workspaces.is_empty()
    }

    /// Switch the active workspace and reload its snapshot.
    pub fn select(&mut self, id: &str) {
        if self.selected.as_deref() == Some(id) {
            return;
        }
        self.selected = Some(id.to_string());
        self.editing_draft_id = None;
        self.integration_health.clear();
        self.inflight_integrations.clear();
        self.reload();
        self.note(format!("Switched to '{id}'."));
    }

    pub fn set_pane(&mut self, pane: Pane) {
        self.pane = pane;
        // Probe lazily the first time the Integrations pane is opened.
        if pane == Pane::Integrations && self.integration_health.is_empty() {
            self.refresh_integrations();
        }
    }

    // ---- sidebar layout -------------------------------------------------

    pub const SIDEBAR_MIN_WIDTH: f32 = 180.0;
    pub const SIDEBAR_MAX_WIDTH: f32 = 520.0;
    pub const SIDEBAR_DEFAULT_WIDTH: f32 = 248.0;

    /// Collapse/expand the workspace sidebar.
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    /// Begin a drag-resize of the sidebar.
    pub fn begin_sidebar_resize(&mut self) {
        self.sidebar_resizing = true;
    }

    /// End a drag-resize of the sidebar.
    pub fn end_sidebar_resize(&mut self) {
        self.sidebar_resizing = false;
    }

    /// Set the sidebar width from a drag position (clamped to sane bounds).
    pub fn set_sidebar_width(&mut self, width: f32) {
        self.sidebar_width = width.clamp(Self::SIDEBAR_MIN_WIDTH, Self::SIDEBAR_MAX_WIDTH);
    }

    /// Reload the registry list and the selected workspace's snapshot from the
    /// engine. Cheap (SQLite reads) and always reflects on-disk truth.
    pub fn reload(&mut self) {
        self.workspaces = self.engine.list_workspaces().to_vec();
        self.agents = self.engine.list_agents().to_vec();
        // Keep the workspace-form agent selection valid / defaulted.
        let valid = self
            .ws_form_agent
            .as_ref()
            .map(|id| self.agents.iter().any(|a| &a.id == id))
            .unwrap_or(false);
        if !valid {
            self.ws_form_agent = self
                .agents
                .iter()
                .find(|a| a.is_default)
                .or_else(|| self.agents.first())
                .map(|a| a.id.clone());
        }
        if self
            .selected
            .as_ref()
            .map(|id| !self.workspaces.iter().any(|w| &w.id == id))
            .unwrap_or(true)
        {
            self.selected = self.workspaces.first().map(|w| w.id.clone());
        }
        let Some(id) = self.selected.clone() else {
            self.approvals.clear();
            self.tasks.clear();
            self.briefs.clear();
            self.schedules.clear();
            self.workflows.clear();
            self.sensors.clear();
            self.integration_health.clear();
            return;
        };
        // Load every approval; the pane filters by state client-side.
        self.approvals = self.engine.list_approvals(&id, false).unwrap_or_default();
        self.tasks = self.engine.list_tasks(&id).unwrap_or_default();
        self.tasks.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // newest first
        self.briefs = self.engine.list_briefs(&id).unwrap_or_default();
        self.briefs.sort_by(|a, b| b.created_at.cmp(&a.created_at)); // newest first
        self.schedules = self.engine.list_schedules(&id).unwrap_or_default();
        self.workflows = self.engine.list_workflows(&id).unwrap_or_default();
        self.sensors = self
            .current()
            .map(|w| w.sensors.clone())
            .unwrap_or_default();
        self.mcp_servers = self
            .current()
            .map(|w| w.mcp_servers.clone())
            .unwrap_or_default();
    }

    /// Re-read everything from the engine (workspace list, agents, and the
    /// selected workspace's snapshot) and report it in the status bar. Use when
    /// on-disk state may have changed out of band — the CLI, the scheduler, the
    /// MCP proxy, or another warren process — so the UI no longer reflects truth.
    /// The last doctor report is left untouched (re-run doctor to refresh it).
    pub fn refresh(&mut self) {
        self.reload();
        self.note("Refreshed.");
    }

    pub fn note(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_is_error = false;
    }

    fn fail(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_is_error = true;
    }

    /// Run an engine action, record its outcome, and reload. The closure returns
    /// the success status line; any `Err` is surfaced in the status bar.
    fn act(&mut self, f: impl FnOnce(&mut Engine) -> anyhow::Result<String>) {
        match f(&mut self.engine) {
            Ok(msg) => self.note(msg),
            Err(e) => self.fail(e.to_string()),
        }
        self.reload();
    }

    fn require_ws(&self) -> Result<String, String> {
        self.selected
            .clone()
            .ok_or_else(|| "no workspace selected".to_string())
    }

    // ---- approvals (F4) -------------------------------------------------

    /// Begin editing an approval's draft (loads into the shared editor).
    pub fn begin_edit_draft(&mut self, id: String) {
        self.editing_draft_id = Some(id);
    }

    pub fn cancel_edit_draft(&mut self) {
        self.editing_draft_id = None;
    }

    pub fn approve(&mut self, id: String, edited_draft: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.editing_draft_id = None;
        self.act(move |eng| {
            let result = eng.approve(&ws, &id, edited_draft)?;
            Ok(format!("Approved {id} → {result}"))
        });
    }

    /// Persist an edited draft on a pending request *without* approving it. The
    /// request stays pending; the human can approve or reject it later.
    pub fn save_draft_edit(&mut self, id: String, draft: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.editing_draft_id = None;
        self.act(move |eng| {
            let a = eng.edit_approval(&ws, &id, Some(draft), None, None)?;
            Ok(format!("Saved draft for {} (still pending)", a.id))
        });
    }

    pub fn reject(&mut self, id: String) {
        self.reject_with(id, None)
    }

    /// Reject with optional feedback surfaced back to the agent (F11).
    pub fn reject_with(&mut self, id: String, feedback: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if self.editing_draft_id.as_deref() == Some(id.as_str()) {
            self.editing_draft_id = None;
        }
        self.act(move |eng| {
            eng.reject(&ws, &id, feedback)?;
            Ok(format!("Rejected {id}"))
        });
    }

    // ---- tasks (F5/F10) -------------------------------------------------

    pub fn add_task(&mut self, title: String, detail: String, checkpoint: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if title.trim().is_empty() {
            return self.fail("task title is required");
        }
        self.act(move |eng| {
            let t = eng.create_task(&ws, title.trim(), detail.trim(), "human", !checkpoint)?;
            Ok(format!("Created task {} — {}", t.id, t.title))
        });
        self.task_form_open = false;
        self.task_checkpoint = false;
    }

    /// Flip a task's detail between truncated and full text. Pure view state —
    /// no engine call.
    pub fn toggle_task_expanded(&mut self, id: String) {
        if !self.expanded_tasks.remove(&id) {
            self.expanded_tasks.insert(id);
        }
    }

    /// Flip a workflow's prompt between truncated and full text. Pure view state.
    pub fn toggle_workflow_expanded(&mut self, id: String) {
        if !self.expanded_workflows.remove(&id) {
            self.expanded_workflows.insert(id);
        }
    }

    pub fn set_markdown_raw(&mut self, key: String, raw: bool) {
        if raw {
            self.raw_markdown.insert(key);
        } else {
            self.raw_markdown.remove(&key);
        }
    }

    pub fn set_markdown_diagram_raw(&mut self, key: String, raw: bool) {
        if raw {
            self.raw_markdown_diagrams.insert(key);
        } else {
            self.raw_markdown_diagrams.remove(&key);
        }
    }

    pub fn set_task_state(&mut self, id: String, state: TaskState) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let t = eng.set_task_state(&ws, &id, state)?;
            Ok(format!("Task {} → {:?}", t.id, t.state))
        });
    }

    pub fn set_task_auto(&mut self, id: String, auto: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let t = eng.set_task_auto(&ws, &id, auto)?;
            Ok(format!(
                "Task {} trust → {}",
                t.id,
                if t.auto { "auto" } else { "checkpoint" }
            ))
        });
    }

    pub fn delete_task(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.delete_task(&ws, &id)?;
            Ok(format!("Deleted task {id}"))
        });
    }

    // ---- feed (read-only briefs) ---------------------------------------

    /// Flip a brief's body between truncated and full. Pure view state.
    pub fn toggle_brief_expanded(&mut self, id: String) {
        if !self.expanded_briefs.remove(&id) {
            self.expanded_briefs.insert(id);
        }
    }

    /// Mark a brief read (`read=true`) or unread (`read=false`).
    pub fn set_brief_read(&mut self, id: String, read: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let b = eng.set_brief_read(&ws, &id, read)?;
            Ok(format!(
                "Brief {} → {}",
                b.id,
                if b.read_at.is_some() {
                    "read"
                } else {
                    "unread"
                }
            ))
        });
    }

    pub fn delete_brief(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.delete_brief(&ws, &id)?;
            Ok(format!("Deleted brief {id}"))
        });
    }

    // ---- workflows ------------------------------------------------------

    /// Display name for a workflow id (for schedule rows). Falls back to the id
    /// if the workflow was deleted out from under the schedule.
    pub fn workflow_name(&self, id: &str) -> String {
        self.workflows
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| format!("{id} (missing)"))
    }

    pub fn add_workflow(&mut self, name: String, command: String, args: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() || command.trim().is_empty() {
            return self.fail("workflow name and command are required");
        }
        let (name, command) = (name.trim().to_string(), command.trim().to_string());
        let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        let agent = self.wf_form_agent.clone();
        self.act(move |eng| {
            let w = eng.add_workflow(&ws, &name, &command, args, agent)?;
            Ok(format!("Added workflow {} — {}", w.id, w.name))
        });
        self.workflow_form_open = false;
        self.wf_form_agent = None;
    }

    pub fn update_workflow(&mut self, id: String, name: String, command: String, args: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() || command.trim().is_empty() {
            return self.fail("workflow name and command are required");
        }
        let (name, command) = (name.trim().to_string(), command.trim().to_string());
        let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        // Always pass the picked agent (Some(None) clears it to the workspace's).
        let agent = Some(self.edit_wf_agent.clone());
        self.act(move |eng| {
            let w =
                eng.update_workflow(&ws, &id, Some(&name), Some(&command), Some(args), agent)?;
            Ok(format!("Updated workflow {} — {}", w.id, w.name))
        });
        self.editing_workflow_id = None;
    }

    pub fn remove_workflow(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_workflow(&ws, &id)?;
            Ok(format!("Removed workflow {id}"))
        });
    }

    pub fn run_workflow(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let (w, result) = eng.run_workflow(&ws, &id)?;
            if result.success {
                match &result.session_id {
                    Some(sid) => Ok(format!(
                        "Launched workflow {} — {} (resume: claude -r {sid})",
                        w.id, w.name
                    )),
                    None => Ok(format!("Launched workflow {} — {}", w.id, w.name)),
                }
            } else {
                Ok(format!("Workflow {} failed to launch.", w.name))
            }
        });
    }

    // ---- schedules (F7) -------------------------------------------------

    pub fn add_schedule(
        &mut self,
        name: String,
        workflow_id: Option<String>,
        cron: String,
        wake: bool,
    ) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() {
            return self.fail("schedule name is required");
        }
        let Some(workflow_id) = workflow_id else {
            return self.fail("pick a workflow for the schedule to run");
        };
        if cron.trim().is_empty() {
            return self.fail("cron expression is required (e.g. */5 * * * *)");
        }
        let spec = ScheduleSpec::new(cron.trim().to_string());
        let name = name.trim().to_string();
        let agent = self.schedule_agent.clone();
        self.act(move |eng| {
            let s = eng.add_schedule(&ws, &name, spec, &workflow_id, agent, wake)?;
            Ok(format!("Added schedule {} — {}", s.id, s.name))
        });
        self.schedule_form_open = false;
        self.schedule_agent = None;
    }

    /// Set (or clear, with `None`) a schedule's agent override after creation.
    pub fn set_schedule_agent(&mut self, id: String, agent: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_agent(&ws, &id, agent)?;
            Ok(format!("Schedule {} agent updated", s.id))
        });
    }

    pub fn remove_schedule(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_schedule(&ws, &id)?;
            Ok(format!("Removed schedule {id}"))
        });
    }

    pub fn set_schedule_enabled(&mut self, id: String, enabled: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_enabled(&ws, &id, enabled)?;
            let verb = if enabled { "Resumed" } else { "Paused" };
            Ok(format!("{verb} schedule {} — {}", s.id, s.name))
        });
    }

    /// Toggle a schedule's wake-from-suspend flag after creation. The flag is
    /// persisted here; the system RTC-wake unit is (re)built separately by
    /// `warren timer wake-sync` (sudo), so the status line reminds the user.
    pub fn set_schedule_wake(&mut self, id: String, wake: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_wake(&ws, &id, wake)?;
            Ok(if s.wake {
                format!(
                    "Schedule {} will wake the machine — run `warren timer wake-sync` (sudo) to arm the RTC alarm",
                    s.name
                )
            } else {
                format!(
                    "Schedule {} no longer wakes the machine — run `warren timer wake-sync` (sudo) to update",
                    s.name
                )
            })
        });
    }

    pub fn run_schedule(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let (s, result) = eng.run_schedule(&ws, &id)?;
            if result.success {
                match &result.session_id {
                    Some(sid) => Ok(format!(
                        "Launched schedule {} — {} (resume: claude -r {sid})",
                        s.id, s.name
                    )),
                    None => Ok(format!("Launched schedule {} — {}", s.id, s.name)),
                }
            } else {
                Ok(format!("Schedule {} failed to launch.", s.name))
            }
        });
    }

    pub fn tick(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let fired = eng.tick(&ws)?;
            if fired.is_empty() {
                Ok("No schedules due.".into())
            } else {
                let n = fired.len();
                let ok = fired.iter().filter(|(_, r)| r.success).count();
                Ok(format!("Ticked: {ok}/{n} schedule(s) ran successfully."))
            }
        });
    }

    // ---- sensors (F2) ---------------------------------------------------

    pub fn bind_sensor(&mut self, kind: SensorKind, scope_key: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if scope_key.trim().is_empty() {
            return self.fail("sensor scope (channel/chat/JQL) is required");
        }
        let scope_key = scope_key.trim().to_string();
        self.act(move |eng| {
            let label = kind.as_str(); // &'static str — read before `kind` is moved
            eng.bind_sensor(
                &ws,
                kind,
                serde_json::json!({ "scope_key": scope_key.clone() }),
            )?;
            Ok(format!("Bound {label} sensor scoped to '{scope_key}'"))
        });
        self.sensor_form_open = false;
    }

    // ---- sync (F8) ------------------------------------------------------

    pub fn commit(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let committed = eng.commit(&ws, "chore: warren snapshot (ui)")?;
            Ok(if committed {
                "Committed workspace snapshot.".into()
            } else {
                "Nothing to commit.".into()
            })
        });
    }

    pub fn push(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.push(&ws)?;
            Ok("Pushed to remote.".into())
        });
    }

    pub fn pull(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.pull(&ws)?;
            Ok("Pulled + rebuilt working db.".into())
        });
    }

    /// One-shot git status for the selected workspace (for the health panel).
    pub fn sync_status(&self) -> String {
        let Some(ws) = self.selected.as_ref() else {
            return "no workspace".into();
        };
        self.engine
            .sync_status(ws)
            .unwrap_or_else(|e| format!("status error: {e}"))
    }

    // ---- integrations ---------------------------------------------------

    /// Re-probe every integration's two-layer health for the selected workspace.
    pub fn refresh_integrations(&mut self) {
        let Some(ws) = self.selected.clone() else {
            self.integration_health.clear();
            return self.fail("no workspace selected");
        };
        match self.engine.integration_health_all(&ws) {
            Ok(h) => {
                self.integration_health = h;
                self.note("Integration health refreshed.");
            }
            Err(e) => self.fail(format!("integration health: {e}")),
        }
    }

    /// Run a lifecycle op (Up/Down/Start/Stop/Restart) on one integration, then
    /// re-probe. `Status` just re-probes that integration's row.
    pub fn integration_op(&mut self, op: LifecycleOp, id: String) {
        let Some(ws) = self.selected.clone() else {
            return self.fail("no workspace selected");
        };
        let outcome = match op {
            LifecycleOp::Up => self
                .engine
                .integration_up(&ws, &id)
                .map(|_| format!("Spawned '{id}'.")),
            LifecycleOp::Down => self
                .engine
                .integration_down(&ws, &id)
                .map(|_| format!("Took '{id}' down (container removed).")),
            LifecycleOp::Start => self
                .engine
                .integration_start(&ws, &id)
                .map(|_| format!("Resumed '{id}'.")),
            LifecycleOp::Stop => self
                .engine
                .integration_stop(&ws, &id)
                .map(|_| format!("Suspended '{id}' (container kept).")),
            LifecycleOp::Restart => self
                .engine
                .integration_restart(&ws, &id)
                .map(|_| format!("Restarted '{id}'.")),
            LifecycleOp::Status => self.engine.integration_health(&ws, &id).map(|h| h.detail),
        };
        match outcome {
            Ok(msg) => {
                if let Ok(h) = self.engine.integration_health_all(&ws) {
                    self.integration_health = h;
                }
                self.note(msg);
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    // ---- workspaces (F1) ------------------------------------------------

    pub fn add_workspace(&mut self, id: String, path: String, name: String, remote: String) {
        if id.trim().is_empty() || path.trim().is_empty() {
            return self.fail("workspace id and path are required");
        }
        let id = id.trim().to_string();
        let path = path.trim().to_string();
        let name = if name.trim().is_empty() {
            id.clone()
        } else {
            name.trim().to_string()
        };
        let remote = {
            let r = remote.trim();
            (!r.is_empty()).then(|| r.to_string())
        };
        let agent = self.ws_form_agent.clone();
        let new_id = id.clone();
        self.act(move |eng| {
            let w = eng.add_workspace(&id, &name, &path, agent.as_deref(), remote)?;
            Ok(format!("Added workspace '{}' at {}", w.id, w.repo_path))
        });
        if !self.status_is_error {
            self.selected = Some(new_id);
            self.workspace_form_open = false;
            self.reload();
        }
    }

    pub fn remove_workspace(&mut self, id: String) {
        self.act(move |eng| {
            eng.remove_workspace(&id)?;
            Ok(format!(
                "Removed '{id}' from registry (folder left on disk)"
            ))
        });
    }

    // ---- agents ---------------------------------------------------------

    /// Register a new agent backend. `command` empty → the kind's default.
    pub fn add_agent(&mut self, id: String, name: String, command: String) {
        if id.trim().is_empty() {
            return self.fail("agent id is required");
        }
        let id = id.trim().to_string();
        let name = name.trim().to_string();
        let command = command.trim().to_string();
        let kind = self.agent_form_kind;
        let custom = (kind == AgentKind::Custom).then(|| self.agent_form_custom());
        self.act(move |eng| {
            let a = eng.add_agent(&id, &name, kind, &command, custom)?;
            Ok(format!("Added agent '{}' ({})", a.id, a.command))
        });
        if !self.status_is_error {
            self.agent_form_open = false;
            self.reload();
        }
    }

    /// The [`CustomLaunch`] config from the add/edit-agent form's knobs.
    fn agent_form_custom(&self) -> CustomLaunch {
        CustomLaunch {
            interactive: self.agent_form_interactive,
            prompt: self.agent_form_prompt.clone(),
        }
    }

    /// Begin editing an agent's name + command (loads into the edit fields).
    /// Seeds the custom-launch knobs from the agent so the form reflects it.
    pub fn begin_edit_agent(&mut self, id: String) {
        if let Some(c) = self
            .agents
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.custom_launch())
        {
            self.agent_form_interactive = c.interactive;
            self.agent_form_prompt = c.prompt;
        }
        self.editing_agent_id = Some(id);
    }

    pub fn cancel_edit_agent(&mut self) {
        self.editing_agent_id = None;
    }

    /// Persist edits to an agent's display name and command. The id and kind
    /// are immutable; empty values fall back to the kind's defaults.
    pub fn update_agent(&mut self, id: String, name: String, command: String) {
        let name = name.trim().to_string();
        let command = command.trim().to_string();
        let id2 = id.clone();
        // Only a Custom agent carries launch knobs to update.
        let custom = self
            .agents
            .iter()
            .find(|a| a.id == id)
            .filter(|a| a.kind == AgentKind::Custom)
            .map(|_| self.agent_form_custom());
        self.act(move |eng| {
            let a = eng.update_agent(&id2, &name, &command, custom)?;
            Ok(format!("Updated agent '{}' ({})", a.id, a.command))
        });
        if !self.status_is_error {
            self.editing_agent_id = None;
            self.reload();
        }
    }

    pub fn remove_agent(&mut self, id: String) {
        self.act(move |eng| {
            eng.remove_agent(&id)?;
            Ok(format!("Removed agent '{id}'"))
        });
        if !self.status_is_error {
            self.reload();
        }
    }

    pub fn set_default_agent(&mut self, id: String) {
        self.act(move |eng| {
            eng.set_default_agent(&id)?;
            Ok(format!("'{id}' is now the default agent"))
        });
        if !self.status_is_error {
            self.reload();
        }
    }

    /// Resolve the selected workspace's folder + interactive launch command.
    /// The command is the agent's launch snippet with no `-p` flag, so running
    /// it in a terminal at the folder gives a full interactive session.
    #[allow(dead_code)]
    pub fn workspace_launch(&self) -> Option<(String, String)> {
        let w = self.current()?;
        let command = self.engine.registry().agent_command(w);
        Some((w.repo_path.clone(), command))
    }

    /// Open the selected workspace folder in the OS file manager.
    #[allow(dead_code)]
    pub fn reveal_workspace(&mut self) {
        let path = match self.current() {
            Some(w) => w.repo_path.clone(),
            None => return self.fail("no workspace selected"),
        };
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        match std::process::Command::new(opener).arg(&path).spawn() {
            Ok(_) => self.note(format!("Opened {path} in file manager")),
            Err(e) => self.fail(format!("could not open file manager (`{opener}`): {e}")),
        }
    }

    // ---- update chip (header) ------------------------------------------

    /// Whether the user muted the update chip entirely (skips the GitHub check).
    pub fn update_dismiss_all(&self) -> bool {
        self.engine.update_dismiss_all()
    }

    /// The release version last dismissed via the chip's `×`, if any.
    pub fn update_dismissed_version(&self) -> Option<String> {
        self.engine.update_dismissed_version()
    }

    /// Persist a per-version dismissal of the update chip.
    pub fn dismiss_update(&mut self, version: &str) {
        if let Err(e) = self.engine.dismiss_update(version) {
            self.fail(format!("could not save dismissal: {e}"));
        }
    }

    /// Open a URL in the user's default browser (used by the update chip).
    pub fn open_url(&mut self, url: &str) {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        match std::process::Command::new(opener).arg(url).spawn() {
            Ok(_) => self.note(format!("Opened {url}")),
            Err(e) => self.fail(format!("could not open browser (`{opener}`): {e}")),
        }
    }

    // ---- wrapped MCP servers (the proxy gate) --------------------------

    /// Register an upstream MCP server and (optionally) classify its gated tools.
    /// `approval_tools_csv` is a comma-separated tool list; empty = none yet.
    pub fn add_mcp_server(&mut self, id: String, command: String, approval_tools_csv: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        let id = id.trim().to_string();
        let command = command.trim().to_string();
        if id.is_empty() || command.is_empty() {
            return self.fail("mcp server needs an id and a command");
        }
        let approval_tools: Vec<String> = approval_tools_csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.act(move |eng| {
            eng.add_mcp_server(
                &ws,
                McpServer {
                    id: id.clone(),
                    command,
                    args: Vec::new(),
                    env: BTreeMap::new(),
                    wrap: WrapPolicy {
                        approval_tools,
                        read_tools: warren_types::ReadTools::Rest,
                        scope: serde_json::Value::Null,
                    },
                    cwd: None,
                },
            )?;
            Ok(format!(
                "Registered MCP server '{id}' (.mcp.json regenerated)"
            ))
        });
        if !self.status_is_error {
            self.mcp_form_open = false;
        }
    }

    pub fn remove_mcp_server(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_mcp_server(&ws, &id)?;
            Ok(format!("Removed MCP server '{id}'"))
        });
    }

    // ---- doctor (F12) ---------------------------------------------------

    /// Run the workspace doctor and stash the report for rendering.
    pub fn run_doctor(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        match self.engine.doctor(&ws) {
            Ok(report) => {
                let fails = report
                    .checks
                    .iter()
                    .filter(|c| matches!(c.status, warren_types::CheckStatus::Fail))
                    .count();
                self.doctor_report = Some(report);
                self.note(format!("Doctor: {fails} failing check(s)"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Apply a deterministic doctor fix, then re-run doctor.
    pub fn doctor_fix(&mut self, check_id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        match self.engine.doctor_fix(&ws, &check_id) {
            Ok(msg) => self.note(msg),
            Err(e) => self.fail(e.to_string()),
        }
        self.reload();
        self.run_doctor();
    }
}
