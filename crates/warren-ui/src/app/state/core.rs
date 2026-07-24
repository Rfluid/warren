use super::*;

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
            brief_form_open: false,
            editing_brief_id: None,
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

    pub(super) fn fail(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_is_error = true;
    }

    /// Run an engine action, record its outcome, and reload. The closure returns
    /// the success status line; any `Err` is surfaced in the status bar.
    pub(super) fn act(&mut self, f: impl FnOnce(&mut Engine) -> anyhow::Result<String>) {
        match f(&mut self.engine) {
            Ok(msg) => self.note(msg),
            Err(e) => self.fail(e.to_string()),
        }
        self.reload();
    }

    pub(super) fn require_ws(&self) -> Result<String, String> {
        self.selected
            .clone()
            .ok_or_else(|| "no workspace selected".to_string())
    }
}
