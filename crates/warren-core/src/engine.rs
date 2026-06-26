//! `Engine` — the orchestration façade and the API boundary every surface
//! (CLI now, GPUI UI and any cloud worker later) talks to.
//!
//! V1 is in-process (Q5): the CLI links the engine directly. The boundary is
//! kept *narrow and serializable* — every method takes/returns plain domain
//! types — so it can later sit behind a loopback socket without callers changing.

use std::path::{Path, PathBuf};

use warren_types::{
    Brief, DoctorReport, McpServer, Schedule, ScheduleSpec, SensorBinding, SensorKind, Task,
    TaskState, Workflow, Workspace, WrapPolicy,
};

use crate::approval::{self, Proposal, Proposed};
use crate::doctor;
use crate::error::{Error, Result};
use crate::memory::{MemoryHit, MemoryIndex};
use crate::registry::Registry;
use crate::runner::{self, RunResult};
use crate::scheduler;
use crate::sessions;
use crate::store::{new_brief, new_task, WorkspaceStore};
use crate::util::now;

pub struct Engine {
    registry: Registry,
}

impl Engine {
    /// Open the engine against the default warren home (`$WARREN_HOME` or `~/.warren`).
    pub fn open_default() -> Result<Self> {
        Self::open(Registry::default_home())
    }

    pub fn open(home: impl AsRef<Path>) -> Result<Self> {
        Ok(Engine {
            registry: Registry::open(home)?,
        })
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    // ---- update chip (desktop app) -------------------------------------

    /// The version last dismissed via the desktop update chip, if any.
    pub fn update_dismissed_version(&self) -> Option<String> {
        self.registry.update_state().dismissed_version.clone()
    }

    /// Whether the user muted the update chip entirely (skips the network check).
    pub fn update_dismiss_all(&self) -> bool {
        self.registry.update_state().dismiss_all
    }

    /// Persist a per-version dismissal of the update chip.
    pub fn dismiss_update(&mut self, version: &str) -> Result<()> {
        self.registry.dismiss_update(version)
    }

    // ---- workspaces (F1/F2) --------------------------------------------

    pub fn add_workspace(
        &mut self,
        id: &str,
        display_name: &str,
        repo_path: &str,
        agent_ref: Option<&str>,
        git_remote: Option<String>,
    ) -> Result<Workspace> {
        self.registry
            .add(id, display_name, repo_path, agent_ref, git_remote)
    }

    // ---- agents ---------------------------------------------------------

    pub fn list_agents(&self) -> &[warren_types::Agent] {
        self.registry.list_agents()
    }

    pub fn add_agent(
        &mut self,
        id: &str,
        display_name: &str,
        kind: warren_types::AgentKind,
        command: &str,
        custom: Option<warren_types::CustomLaunch>,
    ) -> Result<warren_types::Agent> {
        self.registry
            .add_agent(id, display_name, kind, command, custom)
    }

    pub fn update_agent(
        &mut self,
        id: &str,
        display_name: &str,
        command: &str,
        custom: Option<warren_types::CustomLaunch>,
    ) -> Result<warren_types::Agent> {
        self.registry
            .update_agent(id, display_name, command, custom)
    }

    pub fn remove_agent(&mut self, id: &str) -> Result<()> {
        self.registry.remove_agent(id)
    }

    pub fn set_default_agent(&mut self, id: &str) -> Result<()> {
        self.registry.set_default_agent(id)
    }

    pub fn list_workspaces(&self) -> &[Workspace] {
        self.registry.list()
    }

    pub fn get_workspace(&self, id: &str) -> Result<&Workspace> {
        self.registry.get(id)
    }

    pub fn remove_workspace(&mut self, id: &str) -> Result<()> {
        self.registry.remove(id)
    }

    pub fn bind_sensor(
        &mut self,
        id: &str,
        kind: SensorKind,
        scope: serde_json::Value,
    ) -> Result<()> {
        self.registry.add_sensor(id, SensorBinding { kind, scope })
    }

    fn store(&self, id: &str) -> Result<WorkspaceStore> {
        self.registry.store(id)
    }

    // ---- tasks (F5) -----------------------------------------------------

    pub fn create_task(
        &self,
        ws: &str,
        title: &str,
        detail: &str,
        source: &str,
        auto: bool,
    ) -> Result<Task> {
        let store = self.store(ws)?;
        let t = new_task(&ws.to_string(), title, detail, source, auto);
        store.upsert_task(&t)?;
        Ok(t)
    }

    pub fn list_tasks(&self, ws: &str) -> Result<Vec<Task>> {
        self.store(ws)?.list_tasks()
    }

    pub fn get_task(&self, ws: &str, id: &str) -> Result<Task> {
        self.store(ws)?
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))
    }

    /// Paginated task list (newest first), filtered by state. `states` empty
    /// means every state; otherwise the union of those states. Returns
    /// `(page, total)`; `limit <= 0` means no limit.
    pub fn list_tasks_page(
        &self,
        ws: &str,
        states: &[TaskState],
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<Task>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_tasks_page(states, limit, offset)?,
            store.count_tasks(states)?,
        ))
    }

    pub fn set_task_state(&self, ws: &str, id: &str, state: TaskState) -> Result<Task> {
        let store = self.store(ws)?;
        let mut t = store
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))?;
        t.state = state;
        t.updated_at = now();
        store.upsert_task(&t)?;
        Ok(t)
    }

    /// Permanently delete a task. Errors if the id is unknown.
    pub fn delete_task(&self, ws: &str, id: &str) -> Result<()> {
        if !self.store(ws)?.delete_task(id)? {
            return Err(Error::TaskNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Toggle the per-task trust setting (F10). Outward sends still always gate.
    pub fn set_task_auto(&self, ws: &str, id: &str, auto: bool) -> Result<Task> {
        let store = self.store(ws)?;
        let mut t = store
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))?;
        t.auto = auto;
        t.updated_at = now();
        store.upsert_task(&t)?;
        Ok(t)
    }

    // ---- feed (read-only briefs) ---------------------------------------

    /// Post a brief to the workspace feed. Internal work (no gate): a brief is
    /// something for the human to *read*, never an outward send.
    pub fn create_brief(
        &self,
        ws: &str,
        title: &str,
        body: &str,
        source: &str,
        tags: Vec<String>,
    ) -> Result<Brief> {
        let store = self.store(ws)?;
        let b = new_brief(&ws.to_string(), title, body, source, tags);
        store.upsert_brief(&b)?;
        Ok(b)
    }

    pub fn list_briefs(&self, ws: &str) -> Result<Vec<Brief>> {
        self.store(ws)?.list_briefs()
    }

    /// Paginated feed (newest first), optionally unread-only. Returns
    /// `(page, total)`; `limit <= 0` means no limit.
    pub fn list_briefs_page(
        &self,
        ws: &str,
        unread_only: bool,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<Brief>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_briefs_page(unread_only, limit, offset)?,
            store.count_briefs(unread_only)?,
        ))
    }

    pub fn get_brief(&self, ws: &str, id: &str) -> Result<Brief> {
        self.store(ws)?
            .get_brief(id)?
            .ok_or_else(|| Error::BriefNotFound(id.to_string()))
    }

    /// Mark a brief read (`read=true`, stamps now) or unread (`read=false`).
    pub fn set_brief_read(&self, ws: &str, id: &str, read: bool) -> Result<Brief> {
        let store = self.store(ws)?;
        let mut b = store
            .get_brief(id)?
            .ok_or_else(|| Error::BriefNotFound(id.to_string()))?;
        b.read_at = read.then(now);
        store.upsert_brief(&b)?;
        Ok(b)
    }

    /// Permanently delete a brief. Errors if the id is unknown.
    pub fn delete_brief(&self, ws: &str, id: &str) -> Result<()> {
        if !self.store(ws)?.delete_brief(id)? {
            return Err(Error::BriefNotFound(id.to_string()));
        }
        Ok(())
    }

    // ---- approval queue (F4) -------------------------------------------

    /// Propose an actuator call through the gate. Outward sends land as pending
    /// drafts; internal Auto work fires immediately.
    pub fn propose(&self, ws: &str, p: Proposal) -> Result<Proposed> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        approval::propose(
            &store,
            Path::new(&workspace.repo_path),
            &workspace.approval_policy,
            &workspace.mcp_servers,
            p,
        )
    }

    pub fn list_approvals(
        &self,
        ws: &str,
        only_pending: bool,
    ) -> Result<Vec<warren_types::ApprovalRequest>> {
        self.store(ws)?.list_approvals(only_pending)
    }

    /// Paginated approval list (newest first). Returns `(page, total)`;
    /// `limit <= 0` means no limit.
    pub fn list_approvals_page(
        &self,
        ws: &str,
        only_pending: bool,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<warren_types::ApprovalRequest>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_approvals_page(only_pending, limit, offset)?,
            store.count_approvals(only_pending)?,
        ))
    }

    pub fn get_approval(&self, ws: &str, id: &str) -> Result<warren_types::ApprovalRequest> {
        self.store(ws)?
            .get_approval(id)?
            .ok_or_else(|| Error::Invalid(format!("approval not found: {id}")))
    }

    pub fn approve(&self, ws: &str, id: &str, edited_draft: Option<String>) -> Result<String> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        approval::approve(
            &store,
            Path::new(&workspace.repo_path),
            &workspace.mcp_servers,
            id,
            edited_draft,
        )
    }

    /// Revise a still-pending request in place (draft / payload / reason). The
    /// request stays `Pending`, so the human gate is unchanged — this is not an
    /// approve. Returns the updated request.
    pub fn edit_approval(
        &self,
        ws: &str,
        id: &str,
        draft: Option<String>,
        payload: Option<serde_json::Value>,
        reason: Option<String>,
    ) -> Result<warren_types::ApprovalRequest> {
        let store = self.store(ws)?;
        approval::edit(&store, id, draft, payload, reason)
    }

    /// Reject a pending request. `feedback` (optional) is surfaced back to the
    /// agent so it can revise (F11).
    pub fn reject(&self, ws: &str, id: &str, feedback: Option<String>) -> Result<()> {
        let store = self.store(ws)?;
        approval::reject(&store, id, feedback)
    }

    // ---- wrapped MCP servers (the proxy gate) --------------------------

    pub fn add_mcp_server(&mut self, ws: &str, server: McpServer) -> Result<()> {
        self.registry.add_mcp_server(ws, server)
    }

    pub fn set_mcp_wrap(&mut self, ws: &str, server_id: &str, wrap: WrapPolicy) -> Result<()> {
        self.registry.set_mcp_wrap(ws, server_id, wrap)
    }

    pub fn remove_mcp_server(&mut self, ws: &str, server_id: &str) -> Result<()> {
        self.registry.remove_mcp_server(ws, server_id)
    }

    pub fn list_mcp_servers(&self, ws: &str) -> Result<Vec<McpServer>> {
        Ok(self.registry.get(ws)?.mcp_servers.clone())
    }

    pub fn mcp_server(&self, ws: &str, server_id: &str) -> Result<McpServer> {
        self.registry.mcp_server(ws, server_id)
    }

    // ---- doctor (workspace health) -------------------------------------

    /// Run all workspace health checks (F12).
    pub fn doctor(&self, ws: &str) -> Result<DoctorReport> {
        doctor::run(&self.registry, ws)
    }

    /// Apply a deterministic doctor fix by check id.
    pub fn doctor_fix(&self, ws: &str, check_id: &str) -> Result<String> {
        doctor::fix(&self.registry, ws, check_id)
    }

    // ---- memory recall index -------------------------------------------

    /// BM25 full-text search over the workspace's MD memory. Self-heals first: if the
    /// on-disk MD drifted from the index (e.g. files pulled via git), it rebuilds
    /// before querying so recall is never stale.
    pub fn memory_search(&self, ws: &str, query: &str, limit: i64) -> Result<Vec<MemoryHit>> {
        let repo = self.registry.get(ws)?.repo_path.clone();
        let idx = MemoryIndex::open(&repo)?;
        idx.sync_if_stale()?;
        idx.search(query, limit)
    }

    /// Rebuild the recall index from the MD on disk. Returns the indexed doc count.
    pub fn memory_reindex(&self, ws: &str) -> Result<usize> {
        let repo = self.registry.get(ws)?.repo_path.clone();
        MemoryIndex::open(&repo)?.rebuild()
    }

    // ---- workflows ------------------------------------------------------

    /// Create a named, reusable workflow (an agent prompt runnable any time).
    /// `agent_ref` picks which agent runs it (`None` = the workspace's agent);
    /// it is validated against the registry when set.
    pub fn add_workflow(
        &self,
        ws: &str,
        name: &str,
        command: &str,
        args: Vec<String>,
        agent_ref: Option<String>,
    ) -> Result<Workflow> {
        let agent_ref = self.check_agent_ref(agent_ref)?;
        let store = self.store(ws)?;
        let w = scheduler::new_workflow(&ws.to_string(), name, command, args, agent_ref);
        store.upsert_workflow(&w)?;
        Ok(w)
    }

    /// Validate an optional agent override against the registry. An empty string
    /// is treated as "clear" (`None`); an unknown id is an error.
    fn check_agent_ref(&self, agent_ref: Option<String>) -> Result<Option<String>> {
        match agent_ref {
            Some(id) if !id.trim().is_empty() => {
                let id = id.trim().to_string();
                self.registry.get_agent(&id)?;
                Ok(Some(id))
            }
            _ => Ok(None),
        }
    }

    pub fn list_workflows(&self, ws: &str) -> Result<Vec<Workflow>> {
        self.store(ws)?.list_workflows()
    }

    pub fn get_workflow(&self, ws: &str, id: &str) -> Result<Workflow> {
        self.store(ws)?
            .get_workflow(id)?
            .ok_or_else(|| Error::WorkflowNotFound(id.to_string()))
    }

    /// Edit an existing workflow's name/command/args/agent in place. `agent_ref`
    /// of `Some(Some(id))` sets the agent (validated), `Some(None)` clears it back
    /// to the workspace default, and `None` leaves it unchanged.
    pub fn update_workflow(
        &self,
        ws: &str,
        id: &str,
        name: Option<&str>,
        command: Option<&str>,
        args: Option<Vec<String>>,
        agent_ref: Option<Option<String>>,
    ) -> Result<Workflow> {
        let store = self.store(ws)?;
        let mut w = store
            .get_workflow(id)?
            .ok_or_else(|| Error::WorkflowNotFound(id.to_string()))?;
        if let Some(n) = name {
            w.name = n.to_string();
        }
        if let Some(c) = command {
            w.command = c.to_string();
        }
        if let Some(a) = args {
            w.args = a;
        }
        if let Some(ar) = agent_ref {
            w.agent_ref = self.check_agent_ref(ar)?;
        }
        w.updated_at = now();
        store.upsert_workflow(&w)?;
        Ok(w)
    }

    /// Delete a workflow. Refuses if any schedule still references it.
    pub fn remove_workflow(&self, ws: &str, id: &str) -> Result<()> {
        let store = self.store(ws)?;
        if store.workflow_in_use(id)? {
            return Err(Error::WorkflowInUse(id.to_string()));
        }
        if !store.delete_workflow(id)? {
            return Err(Error::WorkflowNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Run a workflow once, immediately, detached. Uses the workflow's agent
    /// override when set, else the workspace's agent.
    pub fn run_workflow(&self, ws: &str, id: &str) -> Result<(Workflow, RunResult)> {
        let workspace = self.registry.get(ws)?.clone();
        let w = self
            .store(ws)?
            .get_workflow(id)?
            .ok_or_else(|| Error::WorkflowNotFound(id.to_string()))?;
        let agent = self
            .registry
            .resolve_run_agent(&workspace, &[w.agent_ref.as_deref()]);
        let result = runner::spawn_detached(&workspace, &agent, &w.name, &w.command, &w.args)?;
        Ok((w, result))
    }

    // ---- schedules (F7) -------------------------------------------------

    /// Add a schedule that runs `workflow_id` on `spec`. `agent_ref` overrides
    /// the agent for this schedule (`None` = the workflow's, then workspace's).
    pub fn add_schedule(
        &self,
        ws: &str,
        name: &str,
        spec: ScheduleSpec,
        workflow_id: &str,
        agent_ref: Option<String>,
        wake: bool,
    ) -> Result<Schedule> {
        let agent_ref = self.check_agent_ref(agent_ref)?;
        scheduler::validate_expr(&spec.expr)
            .map_err(|e| Error::Invalid(format!("invalid cron expression: {e}")))?;
        let store = self.store(ws)?;
        // Reject a schedule that points at a workflow that doesn't exist.
        if store.get_workflow(workflow_id)?.is_none() {
            return Err(Error::WorkflowNotFound(workflow_id.to_string()));
        }
        let s = scheduler::new_schedule(&ws.to_string(), name, spec, workflow_id, agent_ref, wake);
        store.upsert_schedule(&s)?;
        Ok(s)
    }

    pub fn list_schedules(&self, ws: &str) -> Result<Vec<Schedule>> {
        self.store(ws)?.list_schedules()
    }

    pub fn remove_schedule(&self, ws: &str, id: &str) -> Result<()> {
        if !self.store(ws)?.delete_schedule(id)? {
            return Err(Error::ScheduleNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Pause or resume a schedule without deleting it. A paused (disabled)
    /// entry stays in the workspace but is skipped on ticks until re-enabled.
    pub fn set_schedule_enabled(&self, ws: &str, id: &str, enabled: bool) -> Result<Schedule> {
        let store = self.store(ws)?;
        let mut s = store
            .list_schedules()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::ScheduleNotFound(id.to_string()))?;
        s.enabled = enabled;
        store.upsert_schedule(&s)?;
        Ok(s)
    }

    /// Toggle the RTC-wake flag on a schedule. The flag is persisted here; the
    /// actual system wake unit is (re)built by `warren timer wake-sync`.
    pub fn set_schedule_wake(&self, ws: &str, id: &str, wake: bool) -> Result<Schedule> {
        let store = self.store(ws)?;
        let mut s = store
            .list_schedules()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::ScheduleNotFound(id.to_string()))?;
        s.wake = wake;
        store.upsert_schedule(&s)?;
        Ok(s)
    }

    /// Set (or clear, with an empty/`None` value) a schedule's agent override.
    pub fn set_schedule_agent(
        &self,
        ws: &str,
        id: &str,
        agent_ref: Option<String>,
    ) -> Result<Schedule> {
        let agent_ref = self.check_agent_ref(agent_ref)?;
        let store = self.store(ws)?;
        let mut s = store
            .list_schedules()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::ScheduleNotFound(id.to_string()))?;
        s.agent_ref = agent_ref;
        store.upsert_schedule(&s)?;
        Ok(s)
    }

    /// Run a single schedule immediately, regardless of whether it is due.
    /// Updates `last_run` just like a scheduler tick would.
    pub fn run_schedule(&self, ws: &str, id: &str) -> Result<(Schedule, RunResult)> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        let mut s = store
            .list_schedules()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::ScheduleNotFound(id.to_string()))?;
        let wf = store
            .get_workflow(&s.workflow_id)?
            .ok_or_else(|| Error::WorkflowNotFound(s.workflow_id.clone()))?;
        // Schedule override wins over the workflow's, then the workspace's agent.
        let agent = self.registry.resolve_run_agent(
            &workspace,
            &[s.agent_ref.as_deref(), wf.agent_ref.as_deref()],
        );
        // Name the session after the schedule so it's recognizable in Claude's
        // `/resume` picker and the run audit. Schedules launch detached so the
        // spawned session is resumable + picker-visible.
        let result = runner::spawn_detached(&workspace, &agent, &s.name, &wf.command, &wf.args)?;
        s.last_run = Some(now());
        store.upsert_schedule(&s)?;
        Ok((s, result))
    }

    /// Run all due schedules in a workspace once (one scheduler tick). Returns
    /// `(schedule, run result)` per fired entry.
    pub fn tick(&self, ws: &str) -> Result<Vec<(Schedule, RunResult)>> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        let mut fired = Vec::new();
        for mut s in scheduler::due(&store, None)? {
            // Skip a schedule whose workflow was deleted out from under it rather
            // than aborting the whole tick.
            let wf = match store.get_workflow(&s.workflow_id)? {
                Some(wf) => wf,
                None => continue,
            };
            // Schedule override wins over the workflow's, then the workspace's.
            let agent = self.registry.resolve_run_agent(
                &workspace,
                &[s.agent_ref.as_deref(), wf.agent_ref.as_deref()],
            );
            // Name the session after the schedule so it's recognizable in
            // Claude's `/resume` picker and the run audit. Detached so the
            // spawned session is resumable + picker-visible.
            let result =
                runner::spawn_detached(&workspace, &agent, &s.name, &wf.command, &wf.args)?;
            s.last_run = Some(now());
            store.upsert_schedule(&s)?;
            fired.push((s, result));
        }
        Ok(fired)
    }

    // ---- interactive agent (F6) ----------------------------------------

    /// Run the workspace agent once with an ad-hoc prompt.
    pub fn run(&self, ws: &str, prompt: &str) -> Result<RunResult> {
        let workspace = self.registry.get(ws)?.clone();
        let agent = self.registry.resolve_run_agent(&workspace, &[]);
        runner::run_agent(&workspace, &agent, "manual run", prompt, &[])
    }

    // ---- spawned sessions (tmux) ---------------------------------------

    /// List the live agent sessions (detached tmux) warren launched for a
    /// workspace. Each maps to a resumable Claude session (`claude -r <id>`).
    pub fn list_sessions(&self, ws: &str) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        sessions::list(Some(ws))
    }

    /// Kill one live session by its tmux name or its Claude session id. The
    /// Claude Code transcript persists, so it stays resumable afterwards.
    pub fn kill_session(&self, ws: &str, target: &str) -> Result<sessions::Session> {
        self.registry.get(ws)?;
        let found = sessions::list(Some(ws))?
            .into_iter()
            .find(|s| s.name == target || s.session_id == target)
            .ok_or_else(|| {
                Error::Invalid(format!("no live session `{target}` in workspace {ws}"))
            })?;
        sessions::kill(&found.name)?;
        Ok(found)
    }

    /// Kill sessions idle for at least `idle_secs` (no client attached and no
    /// recent activity). Returns the killed sessions; transcripts persist.
    pub fn kill_idle_sessions(&self, ws: &str, idle_secs: i64) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        let at = now();
        let mut killed = Vec::new();
        for s in sessions::list(Some(ws))? {
            if s.is_idle(at, idle_secs) {
                sessions::kill(&s.name)?;
                killed.push(s);
            }
        }
        Ok(killed)
    }

    /// Kill every live session in a workspace. Returns the killed sessions;
    /// transcripts persist (resumable with `claude -r <id>`).
    pub fn kill_all_sessions(&self, ws: &str) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        let mut killed = Vec::new();
        for s in sessions::list(Some(ws))? {
            sessions::kill(&s.name)?;
            killed.push(s);
        }
        Ok(killed)
    }

    // ---- sync (F8) ------------------------------------------------------

    fn repo(&self, ws: &str) -> Result<PathBuf> {
        Ok(PathBuf::from(&self.registry.get(ws)?.repo_path))
    }

    /// Export durable state to text and commit it (durable-as-text, D1=b).
    pub fn commit(&self, ws: &str, message: &str) -> Result<bool> {
        let store = self.store(ws)?;
        store.export_text()?;
        crate::sync::commit_all(&self.repo(ws)?, message)
    }

    pub fn push(&self, ws: &str) -> Result<()> {
        crate::sync::push(&self.repo(ws)?)
    }

    pub fn pull(&self, ws: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        crate::sync::pull(&repo)?;
        // Rebuild the working DB from the freshly-pulled text state.
        let mut store = self.store(ws)?;
        store.import_text()?;
        Ok(())
    }

    pub fn sync_status(&self, ws: &str) -> Result<String> {
        crate::sync::status(&self.repo(ws)?)
    }

    // ---- integrations (the contract layer over docker) ------------------

    /// Discover every integration declared in the workspace
    /// (`integrations/*/integration.toml`).
    pub fn list_integrations(&self, ws: &str) -> Result<Vec<warren_types::Integration>> {
        crate::integration::discover(&self.repo(ws)?)
    }

    /// Load one integration by id.
    pub fn get_integration(&self, ws: &str, id: &str) -> Result<warren_types::Integration> {
        crate::integration::load(&self.repo(ws)?, id)
    }

    /// Spawn an integration: `docker compose up -d` for a bridge; a no-op for a
    /// `direct` one. Also (re)derives its `.mcp.json` wiring so the proxy stays
    /// consistent with the manifest.
    pub fn integration_up(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::mcp_file::upsert_server(&repo, ws, &crate::integration::derive_server(&i))?;
        crate::integration::up(&repo, &i)
    }

    pub fn integration_down(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::down(&repo, &i)
    }

    pub fn integration_restart(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::restart(&repo, &i)
    }

    /// Suspend a bridge integration without removing its container
    /// (`docker compose stop`); the live session survives for a cheap resume.
    /// The soft counterpart to [`Self::integration_down`]. No-op for a direct one.
    pub fn integration_stop(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::stop(&repo, &i)
    }

    /// Resume a previously-stopped bridge integration (`docker compose start`).
    /// The soft counterpart to [`Self::integration_up`] (no recreate / re-wire).
    /// No-op for a direct one.
    pub fn integration_start(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::start(&repo, &i)
    }

    /// Two-layer health (container liveness + readiness probe) for one integration.
    pub fn integration_health(
        &self,
        ws: &str,
        id: &str,
    ) -> Result<warren_types::IntegrationHealth> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        Ok(crate::integration::health(&repo, &i))
    }

    /// Health for every integration in the workspace.
    pub fn integration_health_all(&self, ws: &str) -> Result<Vec<warren_types::IntegrationHealth>> {
        let repo = self.repo(ws)?;
        Ok(crate::integration::discover(&repo)?
            .iter()
            .map(|i| crate::integration::health(&repo, i))
            .collect())
    }

    /// Regenerate `.mcp.json` `warrenServers` from every integration manifest
    /// (the manifest is the source of truth). Returns the synced ids.
    pub fn sync_integrations(&self, ws: &str) -> Result<Vec<String>> {
        crate::integration::sync_mcp(&self.repo(ws)?, ws)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use warren_types::ApprovalState;

    #[test]
    fn end_to_end_outward_send_gates_then_fires() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());

        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();

        // Internal work auto-fires (creates a task via actuator).
        let proposed = engine
            .propose(
                "work",
                Proposal::new(
                    "task.create",
                    serde_json::json!({"title": "triage", "detail": "from msg"}),
                ),
            )
            .unwrap();
        assert!(matches!(proposed, Proposed::Executed { .. }));
        assert_eq!(engine.list_tasks("work").unwrap().len(), 1);

        // Outward send is forced to pending even though default policy is Auto.
        let proposed = engine
            .propose(
                "work",
                Proposal::new("whatsapp.send", serde_json::json!({"to": "boss"}))
                    .draft("Hi boss, on it."),
            )
            .unwrap();
        let pending = match proposed {
            Proposed::Pending(r) => r,
            other => panic!("expected pending, got {other:?}"),
        };
        assert_eq!(pending.state, ApprovalState::Pending);
        assert_eq!(engine.list_approvals("work", true).unwrap().len(), 1);

        // Human edits + approves → it fires.
        let result = engine
            .approve("work", &pending.id, Some("Hi boss, handled.".into()))
            .unwrap();
        assert!(result.contains("sent via whatsapp.send"));
        assert!(engine.list_approvals("work", true).unwrap().is_empty());

        // The send was recorded to the git-tracked outbox.
        let outbox =
            std::fs::read_to_string(repo.path().join("state").join("outbox.jsonl")).unwrap();
        assert!(outbox.contains("Hi boss, handled."));

        // Commit serializes durable state to text.
        engine.commit("work", "test: snapshot").unwrap();
        assert!(repo.path().join("state").join("tasks.json").exists());
        assert!(repo.path().join("state").join("approvals.json").exists());
    }

    #[test]
    fn feed_brief_roundtrips_read_and_delete() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());

        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();

        // Post a brief — it lands unread, never touches the approval queue.
        let b = engine
            .create_brief(
                "work",
                "Sales dashboard recap",
                "Revenue up 4% WoW; 2 deals stalled.",
                "schedule:sch_x",
                vec!["sales".into(), "daily".into()],
            )
            .unwrap();
        assert!(b.read_at.is_none());
        assert_eq!(engine.list_briefs("work").unwrap().len(), 1);
        assert!(engine.list_approvals("work", false).unwrap().is_empty());

        // Unread filter sees it; marking read removes it from the unread page.
        let (unread, total) = engine.list_briefs_page("work", true, 50, 0).unwrap();
        assert_eq!((unread.len(), total), (1, 1));
        let read = engine.set_brief_read("work", &b.id, true).unwrap();
        assert!(read.read_at.is_some());
        assert_eq!(engine.list_briefs_page("work", true, 50, 0).unwrap().1, 0);

        // Commit serializes the feed to git-tracked text.
        engine.commit("work", "test: feed snapshot").unwrap();
        assert!(repo.path().join("state").join("feed.json").exists());

        // Delete removes it; a second delete errors (unknown id).
        engine.delete_brief("work", &b.id).unwrap();
        assert!(engine.list_briefs("work").unwrap().is_empty());
        assert!(engine.delete_brief("work", &b.id).is_err());
    }

    #[test]
    fn mcp_server_registers_regenerates_mcp_json_and_gates() {
        use std::collections::BTreeMap;
        use warren_types::{McpServer, ReadTools, WrapPolicy};

        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());
        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();

        engine
            .add_mcp_server(
                "work",
                McpServer {
                    id: "whatsapp".into(),
                    command: "true".into(), // on PATH; never actually spawned here
                    args: vec![],
                    env: BTreeMap::new(),
                    wrap: WrapPolicy {
                        approval_tools: vec!["send_message".into()],
                        read_tools: ReadTools::Rest,
                        scope: serde_json::Value::Null,
                    },
                    cwd: None,
                },
            )
            .unwrap();

        // `.mcp.json` now wires a `warren-mcp proxy whatsapp` entry.
        let mcp: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(repo.path().join(".mcp.json")).unwrap())
                .unwrap();
        assert_eq!(
            mcp.pointer("/mcpServers/whatsapp/args/0")
                .and_then(|v| v.as_str()),
            Some("proxy")
        );

        // A wrapped act tool ALWAYS gates — never auto-fires, even though the
        // default policy is Auto. (We don't approve it: that would spawn `true`.)
        let proposed = engine
            .propose(
                "work",
                Proposal::new(
                    "mcp:whatsapp.send_message",
                    serde_json::json!({"chat": "x", "message": "hi"}),
                )
                .draft("hi"),
            )
            .unwrap();
        assert!(matches!(proposed, Proposed::Pending(_)));

        // Removing the server drops its proxy entry again.
        engine.remove_mcp_server("work", "whatsapp").unwrap();
        let mcp: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(repo.path().join(".mcp.json")).unwrap())
                .unwrap();
        assert!(mcp.pointer("/mcpServers/whatsapp").is_none());
    }

    #[test]
    fn schedule_wake_flag_persists_and_toggles() {
        use warren_types::ScheduleSpec;

        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());
        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();

        // Added with wake=true → persisted as true.
        let wf = engine
            .add_workflow("work", "nightly", "do the nightly thing", vec![], None)
            .unwrap();
        let s = engine
            .add_schedule(
                "work",
                "nightly",
                ScheduleSpec::new("0 3 * * *"),
                &wf.id,
                None,
                true,
            )
            .unwrap();
        assert!(s.wake);
        let listed = engine.list_schedules("work").unwrap();
        assert_eq!(listed.len(), 1);
        assert!(listed[0].wake);

        // Toggle off, then on again — survives a store round-trip each time.
        let off = engine.set_schedule_wake("work", &s.id, false).unwrap();
        assert!(!off.wake);
        assert!(!engine.list_schedules("work").unwrap()[0].wake);
        let on = engine.set_schedule_wake("work", &s.id, true).unwrap();
        assert!(on.wake);

        // Survives a fresh engine open (read back from SQLite, not cache).
        let engine2 = Engine::open(home.path()).unwrap();
        assert!(engine2.list_schedules("work").unwrap()[0].wake);
    }

    #[test]
    fn workflow_and_schedule_agent_overrides_persist_and_resolve() {
        use warren_types::{AgentKind, ScheduleSpec};

        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());
        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();
        // A second backend to override onto (the seeded "claude" is the default).
        engine
            .add_agent("codex", "Codex", AgentKind::Codex, "", None)
            .unwrap();

        // Workflow pins codex; schedule overrides back to claude.
        let wf = engine
            .add_workflow("work", "nightly", "do it", vec![], Some("codex".into()))
            .unwrap();
        assert_eq!(wf.agent_ref.as_deref(), Some("codex"));
        let s = engine
            .add_schedule(
                "work",
                "nightly",
                ScheduleSpec::new("*/30 * * * *"),
                &wf.id,
                Some("claude".into()),
                false,
            )
            .unwrap();
        assert_eq!(s.agent_ref.as_deref(), Some("claude"));

        // Unknown agent ids are rejected.
        assert!(engine
            .add_workflow("work", "bad", "x", vec![], Some("nope".into()))
            .is_err());

        // Resolution precedence: schedule override → workflow → workspace default.
        let ws = engine.get_workspace("work").unwrap().clone();
        let reg = engine.registry();
        assert_eq!(
            reg.resolve_run_agent(&ws, &[wf.agent_ref.as_deref()]).kind,
            AgentKind::Codex
        );
        assert_eq!(
            reg.resolve_run_agent(&ws, &[s.agent_ref.as_deref(), wf.agent_ref.as_deref()])
                .kind,
            AgentKind::ClaudeCode
        );

        // Clearing the workflow override falls back to the workspace's agent.
        let wf = engine
            .update_workflow("work", &wf.id, None, None, None, Some(None))
            .unwrap();
        assert_eq!(wf.agent_ref, None);

        // Survives a fresh engine open (read back from SQLite text/db).
        let engine2 = Engine::open(home.path()).unwrap();
        let listed = engine2.list_schedules("work").unwrap();
        assert_eq!(listed[0].agent_ref.as_deref(), Some("claude"));
    }

    #[test]
    fn doctor_passes_on_scaffold_then_detects_and_fixes() {
        use warren_types::CheckStatus;

        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        std::env::set_var("WARREN_HOME", home.path());
        let mut engine = Engine::open(home.path()).unwrap();
        engine
            .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
            .unwrap();

        // A freshly-scaffolded workspace is healthy.
        let report = engine.doctor("work").unwrap();
        assert!(
            !report.has_failures(),
            "fresh scaffold should pass: {report:?}"
        );

        // Break the entrypoints → doctor flags it, fix repairs it.
        std::fs::remove_file(repo.path().join("AGENTS.md")).unwrap();
        let report = engine.doctor("work").unwrap();
        let check = report
            .checks
            .iter()
            .find(|c| c.id == "contract.entrypoints")
            .unwrap();
        assert_ne!(check.status, CheckStatus::Ok);

        engine.doctor_fix("work", "contract.entrypoints").unwrap();
        assert!(repo.path().join("AGENTS.md").exists());
        let report = engine.doctor("work").unwrap();
        assert!(report
            .checks
            .iter()
            .find(|c| c.id == "contract.entrypoints")
            .map(|c| c.status == CheckStatus::Ok)
            .unwrap());
    }
}
