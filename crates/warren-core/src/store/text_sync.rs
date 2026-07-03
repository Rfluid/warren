use std::path::Path;

use rusqlite::params;
use warren_types::{ApprovalRequest, Brief, SensorCursor, Task, Workflow};

use crate::error::Result;
use crate::util::{new_id, now};

use super::rows::{approval_state_str, state_str};
use super::WorkspaceStore;

impl WorkspaceStore {
    // ---- git-sync-as-text (D1=b) ---------------------------------------

    /// Serialize all durable tables to diffable JSON under `<repo>/state/`.
    /// Called before a git commit so history is human-readable & mergeable.
    pub fn export_text(&self) -> Result<()> {
        let dir = Self::state_dir(&self.repo_path);
        std::fs::create_dir_all(&dir)?;
        write_json(&dir.join("tasks.json"), &self.list_tasks()?)?;
        write_json(&dir.join("feed.json"), &self.list_briefs()?)?;
        write_json(&dir.join("approvals.json"), &self.list_approvals(false)?)?;
        write_json(&dir.join("workflows.json"), &self.list_workflows()?)?;
        write_json(&dir.join("schedules.json"), &self.list_schedules()?)?;
        write_json(&dir.join("cursors.json"), &self.list_cursors()?)?;
        Ok(())
    }

    /// Rebuild the SQLite tables from the text state (used on fresh checkout/pull).
    pub fn import_text(&mut self) -> Result<()> {
        let dir = Self::state_dir(&self.repo_path);
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM tasks; DELETE FROM feed; DELETE FROM approvals; DELETE FROM workflows; DELETE FROM schedules; DELETE FROM cursors;",
        )?;
        for t in read_json::<Task>(&dir.join("tasks.json"))? {
            tx.execute(
                "INSERT INTO tasks (id,title,detail,state,source,auto,created_at,updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    t.id,
                    t.title,
                    t.detail,
                    state_str(t.state),
                    t.source,
                    t.auto as i64,
                    t.created_at,
                    t.updated_at
                ],
            )?;
        }
        for b in read_json::<Brief>(&dir.join("feed.json"))? {
            tx.execute(
                "INSERT INTO feed (id,title,body,source,tags,read_at,created_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    b.id,
                    b.title,
                    b.body,
                    b.source,
                    serde_json::to_string(&b.tags)?,
                    b.read_at,
                    b.created_at
                ],
            )?;
        }
        for a in read_json::<ApprovalRequest>(&dir.join("approvals.json"))? {
            tx.execute(
                "INSERT INTO approvals (id,actuator,payload,state,draft,reason,source,feedback,created_at,decided_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    a.id,
                    a.actuator,
                    serde_json::to_string(&a.payload)?,
                    approval_state_str(a.state),
                    a.draft,
                    a.reason,
                    a.source,
                    a.feedback,
                    a.created_at,
                    a.decided_at
                ],
            )?;
        }
        for w in read_json::<Workflow>(&dir.join("workflows.json"))? {
            tx.execute(
                "INSERT INTO workflows (id,name,command,args,agent_ref,created_at,updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    w.id,
                    w.name,
                    w.command,
                    serde_json::to_string(&w.args)?,
                    w.agent_ref,
                    w.created_at,
                    w.updated_at
                ],
            )?;
        }
        // Schedules are read as raw JSON so legacy entries (inline `command`/
        // `args`, no `workflow_id`) can be converted to workflows on import.
        for v in read_json::<serde_json::Value>(&dir.join("schedules.json"))? {
            let name = v["name"].as_str().unwrap_or_default().to_string();
            let created_at = v["created_at"].as_i64().unwrap_or_else(now);
            let workflow_id = match v.get("workflow_id").and_then(|x| x.as_str()) {
                Some(wid) => wid.to_string(),
                None => {
                    let wid = new_id("wf");
                    let command = v["command"].as_str().unwrap_or_default().to_string();
                    let args = v
                        .get("args")
                        .map(|a| a.to_string())
                        .unwrap_or_else(|| "[]".into());
                    tx.execute(
                        "INSERT INTO workflows (id,name,command,args,created_at,updated_at)
                         VALUES (?1,?2,?3,?4,?5,?5)",
                        params![wid, name, command, args, created_at],
                    )?;
                    wid
                }
            };
            tx.execute(
                "INSERT INTO schedules (id,name,spec,workflow_id,agent_ref,enabled,wake,last_run,created_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    v["id"].as_str().unwrap_or_default(),
                    name,
                    v["spec"].to_string(),
                    workflow_id,
                    v.get("agent_ref").and_then(|x| x.as_str()),
                    v["enabled"].as_bool().unwrap_or(true) as i64,
                    v["wake"].as_bool().unwrap_or(false) as i64,
                    v["last_run"].as_i64(),
                    created_at
                ],
            )?;
        }
        for c in read_json::<SensorCursor>(&dir.join("cursors.json"))? {
            tx.execute(
                "INSERT INTO cursors (kind,scope_key,last_seen,updated_at) VALUES (?1,?2,?3,?4)",
                params![c.kind.as_str(), c.scope_key, c.last_seen, c.updated_at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut s = serde_json::to_string_pretty(value)?;
    s.push('\n');
    std::fs::write(path, s)?;
    Ok(())
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Vec<T>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = std::fs::read_to_string(path)?;
    if data.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&data)?)
}
