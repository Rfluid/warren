//! Scheduler — per-workspace cron-like entries (F7). This module holds the pure
//! schedule helpers (construction, due-filtering); [`crate::engine::Engine::tick`]
//! drives the actual agent runs so the runner/store wiring stays in one place.

use warren_types::{Schedule, ScheduleSpec, Workflow, WorkspaceId};

use crate::error::Result;
use crate::store::WorkspaceStore;
use crate::util::{new_id, now};

/// Construct a new schedule entry (enabled, never run) that runs `workflow_id`.
/// `agent_ref` overrides which agent runs it (`None` = the workflow's/workspace's).
pub fn new_schedule(
    workspace: &WorkspaceId,
    name: impl Into<String>,
    spec: ScheduleSpec,
    workflow_id: impl Into<String>,
    agent_ref: Option<String>,
    wake: bool,
) -> Schedule {
    Schedule {
        id: new_id("sch"),
        workspace: workspace.clone(),
        name: name.into(),
        spec,
        workflow_id: workflow_id.into(),
        agent_ref,
        enabled: true,
        wake,
        last_run: None,
        created_at: now(),
    }
}

/// Construct a new workflow (a named, reusable agent prompt). `agent_ref` picks
/// which agent runs it (`None` = the workspace's agent).
pub fn new_workflow(
    workspace: &WorkspaceId,
    name: impl Into<String>,
    command: impl Into<String>,
    args: Vec<String>,
    agent_ref: Option<String>,
) -> Workflow {
    let ts = now();
    Workflow {
        id: new_id("wf"),
        workspace: workspace.clone(),
        name: name.into(),
        command: command.into(),
        args,
        agent_ref,
        created_at: ts,
        updated_at: ts,
    }
}

/// Enabled schedules that are due to fire at `at` (default: now).
pub fn due(store: &WorkspaceStore, at: Option<i64>) -> Result<Vec<Schedule>> {
    let at = at.unwrap_or_else(now);
    Ok(store
        .list_schedules()?
        .into_iter()
        .filter(|s| s.enabled && s.spec.is_due(s.last_run, at))
        .collect())
}
