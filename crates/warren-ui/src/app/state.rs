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

mod core;
mod cron;
mod schedules;
mod settings;
mod sync;
mod tasks;
mod workflows;
mod workspaces;

pub use cron::{CronBuilder, CronField, CronMode};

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
    /// Whether the add-brief form is open.
    pub brief_form_open: bool,
    /// Brief being edited inline, if any.
    pub editing_brief_id: Option<String>,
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
