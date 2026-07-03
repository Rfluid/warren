//! Scheduler — per-workspace cron-like entries (F7). This module holds the pure
//! schedule helpers (construction, due-filtering); [`crate::engine::Engine::tick`]
//! drives the actual agent runs so the runner/store wiring stays in one place.

use chrono::{TimeZone, Utc};
use cron::Schedule as CronSchedule;
use std::str::FromStr;
use warren_types::{Schedule, ScheduleSpec, Timestamp, Workflow, WorkspaceId};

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

/// Parse a 5-field cron expression. Users provide standard crontab format
/// (min hour dom month dow); the `cron` crate needs 6 fields (prepend sec=0).
fn parse_cron(expr: &str) -> Option<CronSchedule> {
    CronSchedule::from_str(&format!("0 {expr}")).ok()
}

/// Validate a 5-field cron expression, returning an error string if invalid.
pub fn validate_expr(expr: &str) -> std::result::Result<(), String> {
    CronSchedule::from_str(&format!("0 {expr}"))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Next fire time (unix seconds UTC) strictly after `after`.
pub fn next_run(spec: &ScheduleSpec, after: Timestamp) -> Timestamp {
    let Some(sched) = parse_cron(&spec.expr) else {
        return i64::MAX;
    };
    let dt = Utc
        .timestamp_opt(after, 0)
        .single()
        .unwrap_or_else(|| Utc.timestamp_opt(0, 0).single().unwrap());
    sched
        .after(&dt)
        .next()
        .map(|t| t.timestamp())
        .unwrap_or(i64::MAX)
}

/// The next `n` fire times (unix seconds UTC), strictly increasing, each after
/// the previous. Empty if the expression is invalid. Used to preview a schedule
/// before it is saved.
pub fn upcoming(spec: &ScheduleSpec, after: Timestamp, n: usize) -> Vec<Timestamp> {
    let Some(sched) = parse_cron(&spec.expr) else {
        return Vec::new();
    };
    let dt = Utc
        .timestamp_opt(after, 0)
        .single()
        .unwrap_or_else(|| Utc.timestamp_opt(0, 0).single().unwrap());
    sched.after(&dt).take(n).map(|t| t.timestamp()).collect()
}

/// The next `n` fire times rendered as compact UTC labels ("Mon 06-30 09:30"),
/// for previewing a schedule in a surface that has no date library of its own.
pub fn upcoming_labels(spec: &ScheduleSpec, after: Timestamp, n: usize) -> Vec<String> {
    upcoming(spec, after, n)
        .into_iter()
        .filter_map(|ts| Utc.timestamp_opt(ts, 0).single())
        .map(|dt| dt.format("%a %m-%d %H:%M").to_string())
        .collect()
}

/// Whether this schedule is due to fire at `now` (has not run since last opportunity).
pub fn is_due(spec: &ScheduleSpec, last_run: Option<Timestamp>, now: Timestamp) -> bool {
    next_run(spec, last_run.unwrap_or(0)) <= now
}

/// Enabled schedules that are due to fire at `at` (default: now).
pub fn due(store: &WorkspaceStore, at: Option<i64>) -> Result<Vec<Schedule>> {
    let at = at.unwrap_or_else(now);
    Ok(store
        .list_schedules()?
        .into_iter()
        .filter(|s| s.enabled && is_due(&s.spec, s.last_run, at))
        .collect())
}

#[cfg(test)]
#[path = "scheduler_tests.rs"]
mod tests;
