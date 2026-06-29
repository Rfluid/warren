//! The tool surface warren exposes to the workspace agent over MCP.
//!
//! Scope is deliberate (see `manuals/mcp.md`): the agent can **read** workspace
//! state, **manage** its own tasks/schedules, and **propose** actuator calls —
//! but it can NOT approve or reject. Outward sends still pass the human gate via
//! the UI/CLI; an agent that could self-approve would defeat the whole point of
//! the approval queue. So `queue.approve` / `queue.reject` are intentionally
//! absent here.
//!
//! Every tool here operates on the single workspace this server was launched for
//! (`$WARREN_WORKSPACE`); tools take no workspace argument, which keeps the
//! per-workspace isolation boundary intact — the agent cannot reach across
//! workspaces.
//!
//! [`list_global`] / [`call_global`] (bottom of file) are the **global management**
//! surface (`WARREN_WORKSPACE` unset or `*`): manage workspaces/agents/MCP servers
//! and run any per-workspace tool with a `workspace` arg. It is privileged on
//! purpose (a control plane), but the human gate still holds there too — no
//! approve/reject.

use std::collections::BTreeMap;

use serde_json::{json, Value};
use warren_core::approval::{Proposal, Proposed};
use warren_core::Engine;
use warren_types::{
    AgentKind, CustomLaunch, McpServer, PromptDelivery, ReadTools, ScheduleSpec, TaskState,
    WrapPolicy,
};

/// The tool definitions advertised via `tools/list`.
pub fn list() -> Value {
    json!([
        tool("task_list", "List tasks in the workspace, newest first.", json!({
            "type": "object",
            "properties": {
                "state": {"type": "array", "items": {"type": "string", "enum": ["open","in_progress","done","dropped"]}, "description": "Optional state filter; union of the given states. Omit for every state. A bare string is also accepted."},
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
        tool("feed_post", "Post a brief (a read-only digest) to the workspace feed: an analysis, metrics recap, or summary for the human to READ. Internal/auto — never gated, never an outward send. Gather the material via this workspace's MCP read tools first.", json!({
            "type": "object",
            "properties": {
                "title": {"type": "string"},
                "body": {"type": "string", "description": "Markdown body — the recap/analysis itself."},
                "source": {"type": "string", "description": "Origin, e.g. 'schedule:sch_x' or 'agent'. Defaults to 'agent:mcp'."},
                "tags": {"type": "array", "items": {"type": "string"}, "description": "Optional labels for filtering, e.g. [\"sales\",\"daily\"]."}
            },
            "required": ["title","body"]
        })),
        tool("feed_list", "List feed briefs, newest first. Read-only. Use to check what you already posted (dedup) before posting again.", json!({
            "type": "object",
            "properties": {
                "unread_only": {"type": "boolean", "description": "Only briefs the human hasn't read yet (default false)."},
                "limit": {"type": "integer", "description": "Max rows (default 50, 0 = no limit)."},
                "offset": {"type": "integer", "description": "Rows to skip (default 0)."}
            }
        })),
        tool("feed_get", "Get one feed brief by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("feed_delete", "Permanently delete a feed brief by id. This is irreversible.", json!({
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
        tool("queue_edit",
            "Revise a still-pending approval request in place: replace its draft, payload, and/or reason (omitted fields are left untouched). The request stays pending and still needs a human approval — this is NOT an approve and cannot send anything. The actuator and state are not editable.",
            json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "draft": {"type": "string", "description": "Replace the draft text (outward sends)."},
                    "payload": {"type": "object", "description": "Replace the actuator payload."},
                    "reason": {"type": "string", "description": "Replace the rationale."}
                },
                "required": ["id"]
            })),
        tool("workflow_list", "List the workspace's workflows (named, reusable agent prompts).", json!({"type": "object", "properties": {}})),
        tool("workflow_add", "Create a workflow: a named agent prompt you can run any time or attach to a schedule.", json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "command": {"type": "string", "description": "Prompt handed to the agent."},
                "args": {"type": "array", "items": {"type": "string"}, "description": "Extra CLI flags for the agent binary, e.g. [\"--dangerously-skip-permissions\"]."},
                "agent": {"type": "string", "description": "Agent backend id to run this workflow. Omit to use the workspace's agent."}
            },
            "required": ["name","command"]
        })),
        tool("workflow_update", "Edit a workflow's name, command, args, and/or agent by id.", json!({
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "name": {"type": "string"},
                "command": {"type": "string"},
                "args": {"type": "array", "items": {"type": "string"}},
                "agent": {"type": "string", "description": "Agent backend id to run this workflow (\"\" clears it back to the workspace's agent)."}
            },
            "required": ["id"]
        })),
        tool("workflow_remove", "Delete a workflow by id. Fails if a schedule still references it.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("workflow_run", "Run a workflow once, immediately, by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("schedule_list", "List the workspace's schedules.", json!({"type": "object", "properties": {}})),
        tool("schedule_add", "Add a schedule that runs a workflow on a cron expression (standard 5-field, UTC: min hour dom month dow). Examples: `*/5 * * * *` every 5 min, `30 9 * * *` daily at 09:30 UTC.", json!({
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "Label for the schedule (also the spawned session name)."},
                "workflow_id": {"type": "string", "description": "Id of the workflow this schedule runs."},
                "cron": {"type": "string", "description": "5-field cron expression, UTC (min hour dom month dow). E.g. `30 9 * * *`."},
                "agent": {"type": "string", "description": "Agent backend id to run this schedule. Omit to use the workflow's agent, then the workspace's."},
                "wake": {"type": "boolean", "description": "Wake the machine from suspend so the run fires on time. Needs `warren timer wake-sync` (sudo) to arm the RTC alarm. Only wakes from suspend, not full power-off."}
            },
            "required": ["name","workflow_id","cron"]
        })),
        tool("schedule_remove", "Remove a schedule by id.", json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        })),
        tool("schedule_set_wake", "Toggle a schedule's wake-from-suspend flag by id. After changing it, run `warren timer wake-sync` (sudo) to (re)arm the RTC alarm. Internal config toggle (no outward act, no gate bypass), so it's allowed here.", json!({
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "wake": {"type": "boolean", "description": "true to wake the machine from suspend for this schedule, false to stop. Re-run `warren timer wake-sync` (sudo) after."}
            },
            "required": ["id","wake"]
        })),
        // sensor surface commented out for now — see audit task
        // 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
        // tool("sensor_list", "List sensors bound to the workspace (what it observes).", json!({"type": "object", "properties": {}})),
        tool("doctor_check", "Run the workspace doctor and return the health report (checks + fixes). Read-only.", json!({"type": "object", "properties": {}})),
        tool("doctor_fix", "Apply a deterministic doctor fix by check id. Internal-only (no outward act, no gate bypass), so it's allowed here.", json!({
            "type": "object",
            "properties": {"check": {"type": "string", "description": "The DoctorCheck id to fix."}},
            "required": ["check"]
        })),
        tool("sync_status", "Git status of the workspace.", json!({"type": "object", "properties": {}})),
        tool("integration_list", "List the workspace's integrations (declared adapters over external services) with kind + two-layer health (container liveness + readiness). Read-only; spawning lifecycle stays with the human (CLI/UI).", json!({"type": "object", "properties": {}})),
        tool("integration_status", "Health of one integration by id (container liveness + readiness probe). Read-only.", json!({
            "type": "object",
            "properties": {"id": {"type": "string", "description": "The integration id (its directory name)."}},
            "required": ["id"]
        })),
        tool("workspace_info", "Details of the workspace this server is scoped to.", json!({"type": "object", "properties": {}})),
        tool("memory_search", "Full-text (BM25) search over the workspace's MD memory (facts/patterns/lessons). Read-only recall: returns the most relevant memory files with snippets. Recall with this instead of loading whole memory files into context.", json!({
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Free-text query; words are matched against memory content."},
                "limit": {"type": "integer", "description": "Max hits (default 10)."}
            },
            "required": ["query"]
        })),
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

/// Parse the `key` arg as a state filter: a JSON array of state strings, or a
/// bare string (back-compat). Missing/empty means "every state".
fn parse_states(args: &Value, key: &str) -> Result<Vec<TaskState>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![parse_state(s)?]),
        Some(Value::Array(arr)) => arr
            .iter()
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| format!("'{key}' array entries must be strings"))
                    .and_then(parse_state)
            })
            .collect(),
        Some(_) => Err(format!("'{key}' must be a string or array of strings")),
    }
}

/// Parse a Custom agent's prompt-delivery spec: `positional` (default), `stdin`,
/// `env`, or `flag:<flag>` (e.g. `flag:-p`).
fn parse_prompt_delivery(s: &str) -> PromptDelivery {
    let s = s.trim();
    match s.to_ascii_lowercase().as_str() {
        "stdin" => PromptDelivery::Stdin,
        "env" | "env_only" | "envonly" => PromptDelivery::EnvOnly,
        _ if s.to_ascii_lowercase().starts_with("flag") => {
            let flag = s.split_once(':').map(|(_, f)| f.trim()).unwrap_or("-p");
            PromptDelivery::Flag(flag.to_string())
        }
        _ => PromptDelivery::Positional,
    }
}

/// Build the [`CustomLaunch`] config from a Custom agent's tool args.
fn custom_launch(args: &Value) -> CustomLaunch {
    CustomLaunch {
        interactive: args
            .get("interactive")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        prompt: opt_str(args, "prompt")
            .map(parse_prompt_delivery)
            .unwrap_or_default(),
    }
}

/// Dispatch a `tools/call`. `Ok(text)` becomes a success result; `Err(msg)`
/// becomes a tool error (`isError: true`) — never a protocol-level failure.
pub fn call(eng: &Engine, ws: &str, name: &str, args: &Value) -> Result<String, String> {
    let map = |e: warren_core::error::Error| e.to_string();
    match name {
        "task_list" => {
            let states = parse_states(args, "state")?;
            let limit = i64_or(args, "limit", 50);
            let offset = i64_or(args, "offset", 0);
            let (tasks, total) = eng
                .list_tasks_page(ws, &states, limit, offset)
                .map_err(map)?;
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
        "feed_post" => {
            let title = req_str(args, "title")?;
            let body = req_str(args, "body")?;
            let source = opt_str(args, "source").unwrap_or("agent:mcp");
            let tags = str_vec(args, "tags");
            let b = eng
                .create_brief(ws, title, body, source, tags)
                .map_err(map)?;
            Ok(to_text(&b))
        }
        "feed_list" => {
            let unread_only = args
                .get("unread_only")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let limit = i64_or(args, "limit", 50);
            let offset = i64_or(args, "offset", 0);
            let (briefs, total) = eng
                .list_briefs_page(ws, unread_only, limit, offset)
                .map_err(map)?;
            Ok(
                json!({"briefs": briefs, "total": total, "offset": offset, "limit": limit})
                    .to_string(),
            )
        }
        "feed_get" => {
            let b = eng.get_brief(ws, req_str(args, "id")?).map_err(map)?;
            Ok(to_text(&b))
        }
        "feed_delete" => {
            eng.delete_brief(ws, req_str(args, "id")?).map_err(map)?;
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
        "queue_edit" => {
            let id = req_str(args, "id")?;
            let draft = opt_str(args, "draft").map(str::to_string);
            let payload = args.get("payload").cloned();
            let reason = opt_str(args, "reason").map(str::to_string);
            let a = eng
                .edit_approval(ws, id, draft, payload, reason)
                .map_err(map)?;
            Ok(to_text(&a))
        }
        "workflow_list" => Ok(to_text(&eng.list_workflows(ws).map_err(map)?)),
        "workflow_add" => {
            let name = req_str(args, "name")?;
            let command = req_str(args, "command")?;
            let extra = str_vec(args, "args");
            let agent = opt_str(args, "agent").map(str::to_string);
            let w = eng
                .add_workflow(ws, name, command, extra, agent)
                .map_err(map)?;
            Ok(to_text(&w))
        }
        "workflow_update" => {
            let id = req_str(args, "id")?;
            let name = opt_str(args, "name");
            let command = opt_str(args, "command");
            let extra = args.get("args").map(|_| str_vec(args, "args"));
            // `agent: ""` clears the override; absence leaves it untouched.
            let agent = args.get("agent").map(|_| {
                opt_str(args, "agent")
                    .map(str::to_string)
                    .filter(|s| !s.is_empty())
            });
            let w = eng
                .update_workflow(ws, id, name, command, extra, agent)
                .map_err(map)?;
            Ok(to_text(&w))
        }
        "workflow_remove" => {
            eng.remove_workflow(ws, req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "workflow_run" => {
            let (w, _result) = eng.run_workflow(ws, req_str(args, "id")?).map_err(map)?;
            Ok(format!("launched workflow {} — {}", w.id, w.name))
        }
        "schedule_list" => Ok(to_text(&eng.list_schedules(ws).map_err(map)?)),
        "schedule_add" => {
            let name = req_str(args, "name")?;
            let workflow_id = req_str(args, "workflow_id")?;
            let cron = req_str(args, "cron")?;
            let spec = ScheduleSpec::new(cron.to_string());
            let wake = args.get("wake").and_then(Value::as_bool).unwrap_or(false);
            let agent = opt_str(args, "agent").map(str::to_string);
            let s = eng
                .add_schedule(ws, name, spec, workflow_id, agent, wake)
                .map_err(map)?;
            Ok(to_text(&s))
        }
        "schedule_remove" => {
            eng.remove_schedule(ws, req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "schedule_set_wake" => {
            let id = req_str(args, "id")?;
            let wake = req_bool(args, "wake")?;
            let s = eng.set_schedule_wake(ws, id, wake).map_err(map)?;
            Ok(to_text(&s))
        }
        // sensor surface commented out for now — see audit task
        // 2026-06-26-003-comment-out-sensor-surface-cli-mcp-ui-for-now.
        // "sensor_list" => {
        //     let w = eng.get_workspace(ws).map_err(map)?;
        //     Ok(to_text(&w.sensors))
        // }
        "doctor_check" => Ok(to_text(&eng.doctor(ws).map_err(map)?)),
        "doctor_fix" => {
            let check = req_str(args, "check")?;
            Ok(eng.doctor_fix(ws, check).map_err(map)?)
        }
        "sync_status" => Ok(eng.sync_status(ws).map_err(map)?),
        "integration_list" => Ok(to_text(&eng.integration_health_all(ws).map_err(map)?)),
        "integration_status" => {
            let id = req_str(args, "id")?;
            Ok(to_text(&eng.integration_health(ws, id).map_err(map)?))
        }
        "workspace_info" => Ok(to_text(eng.get_workspace(ws).map_err(map)?)),
        "memory_search" => {
            let query = req_str(args, "query")?;
            let limit = i64_or(args, "limit", 10);
            let hits = eng.memory_search(ws, query, limit).map_err(map)?;
            Ok(json!({"query": query, "hits": hits}).to_string())
        }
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

fn to_text<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|e| format!("serialize error: {e}"))
}

// ========================================================================
// Global (management) mode — `WARREN_WORKSPACE` unset or `*`.
//
// A privileged control-plane surface: manage workspaces, agents, and wrapped
// MCP servers, and run any per-workspace tool by passing a `workspace` arg.
// The human gate still holds: there is NO queue_approve / queue_reject here
// either (invariant 2 is global, not per-workspace). Wire it via a `.mcp.json`
// whose `warren` server sets `WARREN_WORKSPACE` to `*`.
// ========================================================================

/// Tool definitions for global mode: management tools, plus every per-workspace
/// tool with an added required `workspace` argument.
pub fn list_global() -> Value {
    let mut tools = vec![
        tool(
            "workspace_list",
            "List all registered workspaces.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "workspace_show",
            "Show one workspace by id.",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "workspace_add",
            "Register + scaffold a new workspace (F1).",
            json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "path": {"type": "string", "description": "Folder to use as the workspace repo."},
                    "name": {"type": "string"},
                    "agent": {"type": "string", "description": "Agent id (defaults to the default agent)."},
                    "remote": {"type": "string", "description": "Optional git remote URL."}
                },
                "required": ["id", "path"]
            }),
        ),
        tool(
            "workspace_remove",
            "Remove a workspace from the registry (folder left on disk).",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "agent_list",
            "List registered agent backends.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "agent_add",
            "Register an agent backend.",
            json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "kind": {"type": "string", "enum": ["claudecode", "codex", "custom"], "description": "Backend kind. Default claudecode. `custom` runs an arbitrary command."},
                    "name": {"type": "string"},
                    "command": {"type": "string", "description": "Launch command (default per kind; required for custom)."},
                    "interactive": {"type": "boolean", "description": "custom only: run in an interactive tmux session (resumable) vs detached headless. Default true."},
                    "prompt": {"type": "string", "description": "custom only: how the prompt is delivered — `positional` (default), `stdin`, `env`, or `flag:<flag>` (e.g. flag:-p)."}
                },
                "required": ["id"]
            }),
        ),
        tool(
            "agent_remove",
            "Remove an agent backend (must be unused).",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "agent_default",
            "Mark an agent as the default for new workspaces.",
            json!({
                "type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]
            }),
        ),
        tool(
            "mcp_add",
            "Register + wrap an upstream MCP server for a workspace (regenerates its .mcp.json).",
            json!({
                "type": "object",
                "properties": {
                    "workspace": {"type": "string"},
                    "id": {"type": "string", "description": "Server id (also the proxy entry name)."},
                    "command": {"type": "string", "description": "Upstream launch program."},
                    "args": {"type": "array", "items": {"type": "string"}},
                    "env": {"type": "object", "description": "KEY/VALUE environment for the upstream."},
                    "approval_tools": {"type": "array", "items": {"type": "string"}, "description": "Tools that must gate (fail closed)."},
                    "scope": {"type": "object", "description": "Scope warren enforces."}
                },
                "required": ["workspace", "id", "command"]
            }),
        ),
        tool(
            "mcp_list",
            "List a workspace's registered MCP servers.",
            json!({
                "type": "object", "properties": {"workspace": {"type": "string"}}, "required": ["workspace"]
            }),
        ),
        tool(
            "mcp_remove",
            "Remove a workspace's MCP server (regenerates its .mcp.json).",
            json!({
                "type": "object",
                "properties": {"workspace": {"type": "string"}, "id": {"type": "string"}},
                "required": ["workspace", "id"]
            }),
        ),
    ];
    // Every per-workspace tool, with a `workspace` arg injected.
    if let Value::Array(base) = list() {
        for mut t in base {
            inject_workspace_arg(&mut t);
            tools.push(t);
        }
    }
    Value::Array(tools)
}

/// Add a required `workspace` property to a per-workspace tool's input schema.
fn inject_workspace_arg(t: &mut Value) {
    if let Some(schema) = t.get_mut("inputSchema") {
        if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            props.insert(
                "workspace".to_string(),
                json!({"type": "string", "description": "Target workspace id."}),
            );
        }
        let req = schema.get_mut("required").and_then(Value::as_array_mut);
        match req {
            Some(arr) => arr.insert(0, json!("workspace")),
            None => {
                if let Some(obj) = schema.as_object_mut() {
                    obj.insert("required".to_string(), json!(["workspace"]));
                }
            }
        }
    }
}

/// Dispatch a global-mode `tools/call`. Management tools run directly; every
/// other tool reads its `workspace` arg and delegates to the per-workspace
/// [`call`] handler.
pub fn call_global(eng: &mut Engine, name: &str, args: &Value) -> Result<String, String> {
    let map = |e: warren_core::error::Error| e.to_string();
    match name {
        "workspace_list" => Ok(to_text(&eng.list_workspaces())),
        "workspace_show" => Ok(to_text(
            eng.get_workspace(req_str(args, "id")?).map_err(map)?,
        )),
        "workspace_add" => {
            let id = req_str(args, "id")?;
            let path = req_str(args, "path")?;
            let name = opt_str(args, "name").unwrap_or(id);
            let agent = opt_str(args, "agent");
            let remote = opt_str(args, "remote").map(str::to_string);
            let w = eng
                .add_workspace(id, name, path, agent, remote)
                .map_err(map)?;
            Ok(format!("added workspace '{}' at {}", w.id, w.repo_path))
        }
        "workspace_remove" => {
            eng.remove_workspace(req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "agent_list" => Ok(to_text(&eng.list_agents())),
        "agent_add" => {
            let id = req_str(args, "id")?;
            let kind = AgentKind::parse(opt_str(args, "kind").unwrap_or("claudecode"))
                .ok_or_else(|| "unknown agent kind".to_string())?;
            let custom = (kind == AgentKind::Custom).then(|| custom_launch(args));
            let a = eng
                .add_agent(
                    id,
                    opt_str(args, "name").unwrap_or(""),
                    kind,
                    opt_str(args, "command").unwrap_or(""),
                    custom,
                )
                .map_err(map)?;
            Ok(format!("added agent '{}' → {}", a.id, a.command))
        }
        "agent_remove" => {
            eng.remove_agent(req_str(args, "id")?).map_err(map)?;
            Ok("removed".into())
        }
        "agent_default" => {
            eng.set_default_agent(req_str(args, "id")?).map_err(map)?;
            Ok("default set".into())
        }
        "mcp_add" => {
            let ws = req_str(args, "workspace")?;
            let server = McpServer {
                id: req_str(args, "id")?.to_string(),
                command: req_str(args, "command")?.to_string(),
                args: str_vec(args, "args"),
                env: str_map(args, "env"),
                wrap: WrapPolicy {
                    approval_tools: str_vec(args, "approval_tools"),
                    read_tools: ReadTools::Rest,
                    scope: args.get("scope").cloned().unwrap_or(Value::Null),
                },
                cwd: None,
            };
            let id = server.id.clone();
            eng.add_mcp_server(ws, server).map_err(map)?;
            Ok(format!(
                "registered mcp server '{id}' on '{ws}' (.mcp.json regenerated)"
            ))
        }
        "mcp_list" => Ok(to_text(
            &eng.list_mcp_servers(req_str(args, "workspace")?)
                .map_err(map)?,
        )),
        "mcp_remove" => {
            eng.remove_mcp_server(req_str(args, "workspace")?, req_str(args, "id")?)
                .map_err(map)?;
            Ok("removed".into())
        }
        // Everything else is a per-workspace tool: route by the `workspace` arg.
        other => {
            let ws = req_str(args, "workspace")?.to_string();
            call(eng, &ws, other, args)
        }
    }
}

fn str_vec(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn str_map(args: &Value, key: &str) -> BTreeMap<String, String> {
    args.get(key)
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}
