use rusqlite::types::Value as SqlValue;
use warren_types::{
    ApprovalRequest, ApprovalState, Brief, Schedule, ScheduleSpec, SensorCursor, SensorKind, Task,
    TaskState, Workflow, WorkspaceId,
};

// ---- row mappers --------------------------------------------------------

pub(super) fn row_to_task(r: &rusqlite::Row, ws: &WorkspaceId) -> Task {
    Task {
        id: r.get_unwrap("id"),
        workspace: ws.clone(),
        title: r.get_unwrap("title"),
        detail: r.get_unwrap("detail"),
        state: parse_state(&r.get_unwrap::<_, String>("state")),
        source: r.get_unwrap("source"),
        auto: r.get_unwrap::<_, i64>("auto") != 0,
        created_at: r.get_unwrap("created_at"),
        updated_at: r.get_unwrap("updated_at"),
    }
}

pub(super) fn row_to_brief(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Brief> {
    Ok(Brief {
        id: r.get("id")?,
        workspace: ws.clone(),
        title: r.get("title")?,
        body: r.get("body")?,
        source: r.get("source")?,
        tags: serde_json::from_str(&r.get::<_, String>("tags").unwrap_or_else(|_| "[]".into()))
            .unwrap_or_default(),
        read_at: r.get("read_at")?,
        created_at: r.get("created_at")?,
    })
}

pub(super) fn row_to_approval(
    r: &rusqlite::Row,
    ws: &WorkspaceId,
) -> rusqlite::Result<ApprovalRequest> {
    let payload_str: String = r.get("payload")?;
    Ok(ApprovalRequest {
        id: r.get("id")?,
        workspace: ws.clone(),
        actuator: r.get("actuator")?,
        payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
        state: parse_approval_state(&r.get::<_, String>("state")?),
        draft: r.get("draft")?,
        reason: r.get("reason")?,
        source: r.get("source")?,
        feedback: r.get("feedback")?,
        created_at: r.get("created_at")?,
        decided_at: r.get("decided_at")?,
    })
}

pub(super) fn row_to_schedule(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Schedule> {
    let spec_str: String = r.get("spec")?;
    let spec = serde_json::from_str::<ScheduleSpec>(&spec_str)
        .or_else(|_| -> serde_json::Result<ScheduleSpec> {
            // Legacy on-disk format: {"every_minutes":{"minutes":N}} or
            // {"daily_at":{"hour":H,"minute":M}} — convert to 5-field cron.
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "snake_case")]
            enum Legacy {
                EveryMinutes { minutes: u64 },
                DailyAt { hour: u8, minute: u8 },
            }
            serde_json::from_str::<Legacy>(&spec_str).map(|l| match l {
                Legacy::EveryMinutes { minutes } => {
                    ScheduleSpec::new(format!("*/{} * * * *", minutes.max(1)))
                }
                Legacy::DailyAt { hour, minute } => {
                    ScheduleSpec::new(format!("{minute} {hour} * * *"))
                }
            })
        })
        .unwrap_or_else(|_| ScheduleSpec::new("0 * * * *")); // fallback: hourly
    Ok(Schedule {
        id: r.get("id")?,
        workspace: ws.clone(),
        name: r.get("name")?,
        spec,
        workflow_id: r.get("workflow_id")?,
        // `agent_ref` may be absent on a DB created before the column existed.
        agent_ref: r.get::<_, Option<String>>("agent_ref").unwrap_or(None),
        enabled: r.get::<_, i64>("enabled")? != 0,
        wake: r.get::<_, i64>("wake").unwrap_or(0) != 0,
        last_run: r.get("last_run")?,
        created_at: r.get("created_at")?,
    })
}

pub(super) fn row_to_workflow(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Workflow> {
    Ok(Workflow {
        id: r.get("id")?,
        workspace: ws.clone(),
        name: r.get("name")?,
        command: r.get("command")?,
        args: serde_json::from_str(&r.get::<_, String>("args").unwrap_or_else(|_| "[]".into()))
            .unwrap_or_default(),
        // `agent_ref` may be absent on a DB created before the column existed.
        agent_ref: r.get::<_, Option<String>>("agent_ref").unwrap_or(None),
        created_at: r.get("created_at")?,
        updated_at: r.get::<_, Option<i64>>("updated_at")?.unwrap_or(0),
    })
}

pub(super) fn row_to_cursor(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<SensorCursor> {
    let kind_str: String = r.get("kind")?;
    Ok(SensorCursor {
        workspace: ws.clone(),
        kind: SensorKind::parse(&kind_str).unwrap_or(SensorKind::Discord),
        scope_key: r.get("scope_key")?,
        last_seen: r.get("last_seen")?,
        updated_at: r.get("updated_at")?,
    })
}

// ---- enum <-> str -------------------------------------------------------

pub(super) fn state_str(s: TaskState) -> &'static str {
    match s {
        TaskState::Open => "open",
        TaskState::InProgress => "in_progress",
        TaskState::Done => "done",
        TaskState::Dropped => "dropped",
    }
}

fn parse_state(s: &str) -> TaskState {
    TaskState::parse(s).unwrap_or(TaskState::Open)
}

/// `?, ?, …` of `n` placeholders for an `IN (…)` clause.
pub(super) fn state_placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

/// State enums as bindable text values, for an `IN (…)` clause.
pub(super) fn state_binds(states: &[TaskState]) -> Vec<SqlValue> {
    states
        .iter()
        .map(|s| SqlValue::Text(state_str(*s).to_string()))
        .collect()
}

pub(super) fn approval_state_str(s: ApprovalState) -> &'static str {
    match s {
        ApprovalState::Pending => "pending",
        ApprovalState::Approved => "approved",
        ApprovalState::Rejected => "rejected",
        ApprovalState::Executed => "executed",
        ApprovalState::Forbidden => "forbidden",
    }
}

fn parse_approval_state(s: &str) -> ApprovalState {
    match s {
        "approved" => ApprovalState::Approved,
        "rejected" => ApprovalState::Rejected,
        "executed" => ApprovalState::Executed,
        "forbidden" => ApprovalState::Forbidden,
        _ => ApprovalState::Pending,
    }
}
