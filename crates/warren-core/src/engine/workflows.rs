use warren_types::{Schedule, ScheduleSpec, Workflow};

use crate::error::{Error, Result};
use crate::runner::{self, RunResult};
use crate::scheduler;
use crate::util::now;

use super::Engine;

impl Engine {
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
}
