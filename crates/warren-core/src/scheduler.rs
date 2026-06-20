//! Scheduler — per-workspace cron-like entries (F7). This module holds the pure
//! schedule helpers (construction, due-filtering); [`crate::engine::Engine::tick`]
//! drives the actual agent runs so the runner/store wiring stays in one place.

use warren_types::{Schedule, ScheduleSpec, WorkspaceId};

use crate::error::Result;
use crate::store::WorkspaceStore;
use crate::util::{new_id, now};

/// Construct a new schedule entry (Open/enabled, never run).
pub fn new_schedule(
    workspace: &WorkspaceId,
    name: impl Into<String>,
    spec: ScheduleSpec,
    command: impl Into<String>,
    args: Vec<String>,
    wake: bool,
) -> Schedule {
    Schedule {
        id: new_id("sch"),
        workspace: workspace.clone(),
        name: name.into(),
        spec,
        command: command.into(),
        args,
        enabled: true,
        wake,
        last_run: None,
        created_at: now(),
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
