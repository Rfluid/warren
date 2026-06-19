//! The tool surface warren exposes to the workspace agent over MCP.
//!
//! Scope is deliberate (see `manuals/mcp.md`): the agent can **read** workspace
//! state, **manage** its own tasks/schedules, and **propose** actuator calls —
//! but it can NOT approve or reject. Outward sends still pass the human gate via
//! the UI/CLI; an agent that could self-approve would defeat the whole point of
//! the approval queue. So `queue.approve` / `queue.reject` are intentionally
//! absent here.
//!
//! Every tool operates on the single workspace this server was launched for
//! (`$WARREN_WORKSPACE`); tools take no workspace argument, which keeps the
//! per-workspace isolation boundary intact — the agent cannot reach across
//! workspaces.

use serde_json::{json, Value};
use warren_core::approval::{Proposal, Proposed};
use warren_core::Engine;
use warren_types::{ScheduleSpec, TaskState};

/// The tool definitions advertised via `tools/list`.
pub fn list() -> Value {
    json!([
        tool("task_list", "List tasks in the workspace, newest first.", json!({
            "type": "object",
            "properties": {
                "state": {"type": "string", "enum": ["open","in_progress","done","dropped"], "description": "Optional state filter."},
                "limit": {"type": "integer", "description": "Max rows (default 50, 0 = no limit)."},
                "offset": {"type": "integer", "description": "Rows to skip (default 0)."}
            }
        })),
        tool("task_get", "Get one task by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("task_create", "Create a task (internal work). Use checkpoint=true to make its actions require approval.", json!({
            "type": "object",
            "properties": {
                "title": {"type": "string"},
                "detail": {"type": "string"},
                "source": {"type": "string", "description": "Origin, e.g. 'agent' or 'sensor:discord#123'. Defaults to 'agent:mcp'."},
                "checkpoint": {"type": "boolean", "description": "Require approval for this task's actions (default false = auto)."}
            },
            "required": ["title"]
        })),
        tool("task_set_state", "Set a task's state.", json!({
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "state": {"type": "string", "enum": ["open","in_progress","done","dropped"]}
            },
            "required": ["id","state"]
        })),
        tool("task_set_trust", "Set per-task trust: auto=true runs internal actions without a gate; auto=false makes them require approval.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}, "auto": {"type": "boolean"}},
            "required": ["id","auto"]
        })),
        tool("task_delete", "Permanently delete a task by id. This is irreversible.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("queue_list", "List approval-queue requests, newest first. Read-only — the agent cannot approve or reject.", json!({
            "type": "object",
            "properties": {
                "only_pending": {"type": "boolean", "description": "Default true."},
                "limit": {"type": "integer"},
                "offset": {"type": "integer"}
            }
        })),
        tool("queue_show", "Show one approval request by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("schedule_list", "List the workspace's schedules.", json!({"type": "object", "properties": {}})),
        tool("schedule_add", "Add a schedule. Pass exactly one of every_minutes or daily_at (HH:MM, UTC).", json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "command": {"type": "string", "description": "Prompt handed to the agent when due."},
                "every_minutes": {"type": "integer"},
                "daily_at": {"type": "string", "description": "HH:MM in 24h UTC."}
            },
            "required": ["name","command"]
        })),
        tool("schedule_remove", "Remove a schedule by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("sensor_list", "List sensors bound to the workspace (what it observes).", json!({"type": "object", "properties": {}})),
        tool("doctor_check", "Run the workspace doctor and return the health report (checks + fixes). Read-only.", json!({"type": "object", "properties": {}})),
        tool("doctor_fix", "Apply a deterministic doctor fix by check id. Internal-only (no outward act, no gate bypass), so it's allowed here.", json!({
            "type": "object",
            "properties": {"check": {"type": "string", "description": "The DoctorCheck id to fix."}},
            "required": ["check"]
        })),
        tool("sync_status", "Git status of the workspace.", json!({"type": "object", "properties": {}})),
        tool("workspace_info", "Details of the workspace this server is scoped to.", json!({"type": "object", "properties": {}})),
        tool("actuator_propose",
            "Propose an actuator call through the approval gate. Internal calls (git.commit, task.*, memory.write) auto-fire; outward sends (*.send, jira.comment/transition, email.send) ALWAYS queue for human approval — you cannot send them yourself.",
            json!({
                "type": "object",
                "properties": {
                    "actuator": {"type": "string", "description": "e.g. git.commit, memory.write, whatsapp.send"},
                    "payload": {"type": "object", "description": "Actuator-specific fields."},
                    "draft": {"type": "string", "description": "Editable draft text for outward sends."},
                    "reason": {"type": "string", "description": "Why you are proposing this."}
                },
                "required": ["actuator"]
            })),
    ])
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({"name": name, "description": description, "inputSchema": input_schema})
}

// ---- argument helpers ---------------------------------------------------

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing required string arg '{key}'"))
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn req_bool(args: &Value, key: &str) -> Result<bool, String> {
    args.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("missing required boolean arg '{key}'"))
}

fn i64_or(args: &Value, key: &str, default: i64) -> i64 {
    args.get(key).and_then(Value::as_i64).unwrap_or(default)
}

fn parse_state(s: &str) -> Result<TaskState, String> {
    TaskState::parse(s).ok_or_else(|| format!("bad state '{s}' (open|in_progress|done|dropped)"))
}

/// Dispatch a `tools/call`. `Ok(text)` becomes a success result; `Err(msg)`
/// becomes a tool error (`isError: true`) — never a protocol-level failure.
pub fn call(eng: &Engine, ws: &str, name: &str, args: &Value) -> Result<String, String> {
    let map = |e: warren_core::error::Error| e.to_string();
    match name {
        "task_list" => {
            let state = match opt_str(args, "state") {
                Some(s) => Some(parse_state(s)?),
                None => None,
            };
            let limit = i64_or(args, "limit", 50);
            let offset = i64_or(args, "offset", 0);
            let (tasks, total) = eng.list_tasks_page(ws, state, limit, offset).map_err(map)?;
            Ok(
                json!({"tasks": tasks, "total": total, "offset": offset, "limit": limit})
                    .to_string(),
            )
        }
        "task_get" => {
            let t = eng.get_task(ws, req_str(args, "id")?).map_err(map)?;
            Ok(to_text(&t))
        }
        "task_create" => {
            let title = req_str(args, "title")?;
            let detail = opt_str(args, "detail").unwrap_or("");
            let source = opt_str(args, "source").unwrap_or("agent:mcp");
            let checkpoint = args
                .get("checkpoint")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let t = eng
                .create_task(ws, title, detail, source, !checkpoint)
                .map_err(map)?;
            Ok(to_text(&t))
        }
        "task_set_state" => {
            let id = req_str(args, "id")?;
            let state = parse_state(req_str(args, "state")?)?;
            let t = eng.set_task_state(ws, id, state).map_err(map)?;
            Ok(to_text(&t))
        }
        "task_set_trust" => {
            let id = req_str(args, "id")?;
            let auto = req_bool(args, "auto")?;
            let t = eng.set_task_auto(ws, id, auto).map_err(map)?;
            Ok(to_text(&t))
        }
        "task_delete" => {
            eng.delete_task(ws, req_str(args, "id")?).map_err(map)?;
            Ok("deleted".into())
        }
        "queue_list" => {
            let only_pending = args
                .get("only_pending")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let limit = i64_or(args, "limit", 50);
            let offset = i64_or(args, "offset", 0);
            let (items, total) = eng
                .list_approvals_page(ws, only_pending, limit, offset)
                .map_err(map)?;
            Ok(
                json!({"approvals": items, "total": total, "offset": offset, "limit": limit})
                    .to_string(),
            )
        }
        "queue_show" => {
            let a = eng.get_approval(ws, req_str(args, "id")?).map_err(map)?;
            Ok(to_text(&a))
        }
        "schedule_list" => Ok(to_text(&eng.list_schedules(ws).map_err(map)?)),
        "schedule_add" => {
            let name = req_str(args, "name")?;
            let command = req_str(args, "command")?;
            let spec = schedule_spec(args)?;
            let s = eng.add_schedule(ws, name, spec, command).map_err(map)?;
            Ok(to_text(&s))
        }
        "schedule_remove" => {
            eng.remove_schedule(ws, req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "sensor_list" => {
            let w = eng.get_workspace(ws).map_err(map)?;
            Ok(to_text(&w.sensors))
        }
        "doctor_check" => Ok(to_text(&eng.doctor(ws).map_err(map)?)),
        "doctor_fix" => {
            let check = req_str(args, "check")?;
            Ok(eng.doctor_fix(ws, check).map_err(map)?)
        }
        "sync_status" => Ok(eng.sync_status(ws).map_err(map)?),
        "workspace_info" => Ok(to_text(eng.get_workspace(ws).map_err(map)?)),
        "actuator_propose" => {
            let actuator = req_str(args, "actuator")?.to_string();
            let payload = args.get("payload").cloned().unwrap_or_else(|| json!({}));
            let mut p = Proposal::new(actuator, payload).source("agent:mcp");
            if let Some(d) = opt_str(args, "draft") {
                p = p.draft(d);
            }
            if let Some(r) = opt_str(args, "reason") {
                p = p.reason(r);
            }
            match eng.propose(ws, p).map_err(map)? {
                Proposed::Executed { request, result } => Ok(
                    json!({"outcome": "executed", "actuator": request.actuator, "result": result})
                        .to_string(),
                ),
                Proposed::Pending(r) => Ok(json!({
                    "outcome": "pending",
                    "id": r.id,
                    "actuator": r.actuator,
                    "note": "queued for human approval — you cannot approve it yourself"
                })
                .to_string()),
                Proposed::Forbidden(r) => {
                    Ok(json!({"outcome": "forbidden", "actuator": r.actuator}).to_string())
                }
            }
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}

fn schedule_spec(args: &Value) -> Result<ScheduleSpec, String> {
    let every = args.get("every_minutes").and_then(Value::as_u64);
    let daily = opt_str(args, "daily_at");
    match (every, daily) {
        (Some(m), None) => Ok(ScheduleSpec::EveryMinutes { minutes: m }),
        (None, Some(hhmm)) => {
            let (h, m) = hhmm
                .split_once(':')
                .ok_or_else(|| format!("daily_at must be HH:MM, got '{hhmm}'"))?;
            let hour: u8 = h.parse().map_err(|_| "bad hour".to_string())?;
            let minute: u8 = m.parse().map_err(|_| "bad minute".to_string())?;
            if hour >= 24 || minute >= 60 {
                return Err("daily_at out of range".into());
            }
            Ok(ScheduleSpec::DailyAt { hour, minute })
        }
        _ => Err("pass exactly one of every_minutes or daily_at".into()),
    }
}

fn to_text<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|e| format!("serialize error: {e}"))
}
