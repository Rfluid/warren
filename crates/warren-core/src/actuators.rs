//! Actuator dispatch — the only place side effects actually happen.
//!
//! Nothing here is callable directly by the brain: every actuator call arrives
//! as an [`ApprovalRequest`] that has already passed the gate (see
//! [`crate::approval`]). This module just performs the effect once approved and
//! records it to the workspace audit log (F9).
//!
//! Outward `*.send` actuators "send on the wire" — for v1 the wire is a local,
//! git-tracked outbox (`state/outbox.jsonl`); real adapters (Discord/WhatsApp)
//! slot in here behind the same gate without changing the safety model.

use std::path::Path;

use serde_json::Value;
use warren_types::{is_outward, ApprovalRequest, TaskState};

use crate::error::{Error, Result};
use crate::store::{new_task, WorkspaceStore};
use crate::util::now;

/// Execute an approved actuator call. Returns a human-readable result summary.
pub fn execute(store: &WorkspaceStore, repo_path: &Path, req: &ApprovalRequest) -> Result<String> {
    let result = match req.actuator.as_str() {
        "git.commit" => {
            store.export_text()?;
            let msg = str_field(&req.payload, "message")
                .unwrap_or("chore: warren auto-commit")
                .to_string();
            let committed = crate::sync::commit_all(repo_path, &msg)?;
            if committed {
                format!("committed: {msg}")
            } else {
                "nothing to commit".to_string()
            }
        }
        "task.create" => {
            let title = str_field(&req.payload, "title")
                .ok_or_else(|| Error::Invalid("task.create needs 'title'".into()))?;
            let detail = str_field(&req.payload, "detail").unwrap_or("");
            let source = str_field(&req.payload, "source").unwrap_or("agent");
            let t = new_task(store.workspace(), title, detail, source, true);
            store.upsert_task(&t)?;
            format!("task created: {} ({})", t.title, t.id)
        }
        "task.update" => {
            let id = str_field(&req.payload, "id")
                .ok_or_else(|| Error::Invalid("task.update needs 'id'".into()))?;
            let mut t = store
                .get_task(id)?
                .ok_or_else(|| Error::TaskNotFound(id.to_string()))?;
            if let Some(s) = str_field(&req.payload, "state") {
                t.state = TaskState::parse(s)
                    .ok_or_else(|| Error::Invalid(format!("bad task state: {s}")))?;
            }
            if let Some(v) = str_field(&req.payload, "title") {
                t.title = v.to_string();
            }
            if let Some(v) = str_field(&req.payload, "detail") {
                t.detail = v.to_string();
            }
            t.updated_at = now();
            store.upsert_task(&t)?;
            format!("task updated: {}", t.id)
        }
        "memory.write" => {
            let rel = str_field(&req.payload, "path")
                .ok_or_else(|| Error::Invalid("memory.write needs 'path'".into()))?;
            let content = str_field(&req.payload, "content").unwrap_or("");
            let safe = sanitize_rel(rel)?;
            let dest = repo_path.join(".agent").join("memory").join(&safe);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&dest, content)?;
            format!("memory written: .agent/memory/{safe}")
        }
        name if is_outward(name) => {
            // Outward send. The human-edited draft is the source of truth for
            // the body; fall back to payload.body if no draft was set.
            let body = req
                .draft
                .as_deref()
                .or_else(|| str_field(&req.payload, "body"))
                .unwrap_or("");
            let to = str_field(&req.payload, "to").unwrap_or("(unspecified)");
            let entry = serde_json::json!({
                "ts": now(),
                "actuator": name,
                "to": to,
                "body": body,
            });
            append_line(
                &repo_path.join("state").join("outbox.jsonl"),
                &entry.to_string(),
            )?;
            format!("sent via {name} → {to}")
        }
        other => return Err(Error::UnknownActuator(other.to_string())),
    };

    audit(repo_path, req, &result)?;
    Ok(result)
}

/// Append the fired actuator to the workspace audit log (F9).
fn audit(repo_path: &Path, req: &ApprovalRequest, result: &str) -> Result<()> {
    let line = serde_json::json!({
        "ts": now(),
        "approval": req.id,
        "actuator": req.actuator,
        "source": req.source,
        "result": result,
    });
    let dir = repo_path.join(".agent").join("audit");
    std::fs::create_dir_all(&dir)?;
    append_line(&dir.join("actuators.jsonl"), &line.to_string())?;
    Ok(())
}

fn append_line(path: &Path, line: &str) -> Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(f, "{line}")?;
    Ok(())
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str())
}

/// Reject path traversal / absolute paths for memory writes.
fn sanitize_rel(rel: &str) -> Result<String> {
    let p = Path::new(rel);
    if p.is_absolute() || rel.split('/').any(|c| c == "..") {
        return Err(Error::Invalid(format!("unsafe memory path: {rel}")));
    }
    Ok(rel.to_string())
}
