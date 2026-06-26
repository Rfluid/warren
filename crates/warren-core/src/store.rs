//! Per-workspace durable store.
//!
//! Working store is SQLite at `<repo>/.warren/state.db` (gitignored). Durable
//! state is **git-synced as text** (D1=b, see `docs/engineering/data-model.md`): every commit
//! exports the durable tables to diffable JSON under `<repo>/state/` and those
//! files are what git tracks. On a fresh checkout / pull the `.db` is rebuilt by
//! [`WorkspaceStore::import_text`]. The DB itself never enters git.

use std::path::{Path, PathBuf};

use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use warren_types::{
    ApprovalRequest, ApprovalState, Brief, Schedule, ScheduleSpec, SensorCursor, SensorKind, Task,
    TaskState, Workflow, WorkspaceId,
};

use crate::error::Result;
use crate::util::{new_id, now};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS tasks (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    detail      TEXT NOT NULL,
    state       TEXT NOT NULL,
    source      TEXT NOT NULL,
    auto        INTEGER NOT NULL DEFAULT 1,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS feed (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    body        TEXT NOT NULL,
    source      TEXT NOT NULL,
    tags        TEXT NOT NULL DEFAULT '[]',
    read_at     INTEGER,
    created_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS approvals (
    id          TEXT PRIMARY KEY,
    actuator    TEXT NOT NULL,
    payload     TEXT NOT NULL,
    state       TEXT NOT NULL,
    draft       TEXT,
    reason      TEXT,
    source      TEXT,
    feedback    TEXT,
    created_at  INTEGER NOT NULL,
    decided_at  INTEGER
);
CREATE TABLE IF NOT EXISTS workflows (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    command     TEXT NOT NULL,
    args        TEXT NOT NULL DEFAULT '[]',
    agent_ref   TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS schedules (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    spec        TEXT NOT NULL,
    workflow_id TEXT NOT NULL,
    agent_ref   TEXT,
    enabled     INTEGER NOT NULL DEFAULT 1,
    wake        INTEGER NOT NULL DEFAULT 0,
    last_run    INTEGER,
    created_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS cursors (
    kind        TEXT NOT NULL,
    scope_key   TEXT NOT NULL,
    last_seen   TEXT,
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (kind, scope_key)
);
CREATE TABLE IF NOT EXISTS config (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL
);
"#;

/// The durable store for a single workspace.
pub struct WorkspaceStore {
    conn: Connection,
    workspace: WorkspaceId,
    repo_path: PathBuf,
}

impl WorkspaceStore {
    /// Directory holding the text-serialized durable state (git-tracked).
    pub fn state_dir(repo_path: &Path) -> PathBuf {
        repo_path.join("state")
    }

    /// Path to the working SQLite db (gitignored).
    pub fn db_path(repo_path: &Path) -> PathBuf {
        repo_path.join(".warren").join("state.db")
    }

    /// Open (creating if needed) the store for a workspace. If the working DB is
    /// missing but text state exists, the DB is rebuilt from text first.
    pub fn open(workspace: &WorkspaceId, repo_path: impl AsRef<Path>) -> Result<Self> {
        let repo_path = repo_path.as_ref().to_path_buf();
        let db_path = Self::db_path(&repo_path);
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let fresh = !db_path.exists();
        let conn = Connection::open(&db_path)?;
        conn.execute_batch(SCHEMA)?;
        // Migration for DBs created before `feedback` existed (F11). Ignored if
        // the column is already present.
        let _ = conn.execute("ALTER TABLE approvals ADD COLUMN feedback TEXT", []);
        // Migration: per-workflow / per-schedule agent override. Ignored once the
        // column exists.
        let _ = conn.execute("ALTER TABLE workflows ADD COLUMN agent_ref TEXT", []);
        let _ = conn.execute("ALTER TABLE schedules ADD COLUMN agent_ref TEXT", []);
        // Migration: pre-workflows schedules carried an inline prompt. Extract
        // each into a workflow and rewrite the table to reference it.
        migrate_legacy_schedules(&conn)?;
        let mut store = WorkspaceStore {
            conn,
            workspace: workspace.clone(),
            repo_path,
        };
        if fresh && Self::state_dir(&store.repo_path).exists() {
            store.import_text()?;
        }
        Ok(store)
    }

    pub fn workspace(&self) -> &WorkspaceId {
        &self.workspace
    }

    // ---- tasks ----------------------------------------------------------

    pub fn upsert_task(&self, t: &Task) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tasks (id,title,detail,state,source,auto,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET
               title=?2, detail=?3, state=?4, source=?5, auto=?6, updated_at=?8",
            params![
                t.id,
                t.title,
                t.detail,
                state_str(t.state),
                t.source,
                t.auto as i64,
                t.created_at,
                t.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: &str) -> Result<bool> {
        let n = self
            .conn
            .execute("DELETE FROM tasks WHERE id=?1", params![id])?;
        Ok(n > 0)
    }

    pub fn get_task(&self, id: &str) -> Result<Option<Task>> {
        let ws = self.workspace.clone();
        Ok(self
            .conn
            .query_row("SELECT * FROM tasks WHERE id=?1", params![id], |r| {
                Ok(row_to_task(r, &ws))
            })
            .optional()?)
    }

    pub fn list_tasks(&self) -> Result<Vec<Task>> {
        let ws = self.workspace.clone();
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM tasks ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| Ok(row_to_task(r, &ws)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Paginated task list, newest first, optionally filtered by state.
    /// `states` empty means "every state"; otherwise the union of those states.
    /// `limit <= 0` means "no limit". Used by the CLI/MCP for bounded reads.
    pub fn list_tasks_page(
        &self,
        states: &[TaskState],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Task>> {
        let ws = self.workspace.clone();
        let lim = if limit <= 0 { -1 } else { limit };
        let off = offset.max(0);
        let rows = if states.is_empty() {
            let mut stmt = self
                .conn
                .prepare("SELECT * FROM tasks ORDER BY created_at DESC LIMIT ?1 OFFSET ?2")?;
            let v = stmt
                .query_map(params![lim, off], |r| Ok(row_to_task(r, &ws)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            v
        } else {
            let placeholders = state_placeholders(states.len());
            let sql = format!(
                "SELECT * FROM tasks WHERE state IN ({placeholders}) \
                 ORDER BY created_at DESC LIMIT ? OFFSET ?"
            );
            let mut binds = state_binds(states);
            binds.push(SqlValue::Integer(lim));
            binds.push(SqlValue::Integer(off));
            let mut stmt = self.conn.prepare(&sql)?;
            let v = stmt
                .query_map(params_from_iter(binds), |r| Ok(row_to_task(r, &ws)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        Ok(rows)
    }

    /// Total task count, optionally filtered by state (for pagination headers).
    /// `states` empty means "every state"; otherwise the union of those states.
    pub fn count_tasks(&self, states: &[TaskState]) -> Result<i64> {
        let n = if states.is_empty() {
            self.conn
                .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))?
        } else {
            let placeholders = state_placeholders(states.len());
            let sql = format!("SELECT COUNT(*) FROM tasks WHERE state IN ({placeholders})");
            self.conn
                .query_row(&sql, params_from_iter(state_binds(states)), |r| r.get(0))?
        };
        Ok(n)
    }

    // ---- feed (briefs) --------------------------------------------------

    pub fn upsert_brief(&self, b: &Brief) -> Result<()> {
        self.conn.execute(
            "INSERT INTO feed (id,title,body,source,tags,read_at,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET
               title=?2, body=?3, source=?4, tags=?5, read_at=?6",
            params![
                b.id,
                b.title,
                b.body,
                b.source,
                serde_json::to_string(&b.tags)?,
                b.read_at,
                b.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_brief(&self, id: &str) -> Result<bool> {
        let n = self
            .conn
            .execute("DELETE FROM feed WHERE id=?1", params![id])?;
        Ok(n > 0)
    }

    pub fn get_brief(&self, id: &str) -> Result<Option<Brief>> {
        let ws = self.workspace.clone();
        Ok(self
            .conn
            .query_row("SELECT * FROM feed WHERE id=?1", params![id], |r| {
                row_to_brief(r, &ws)
            })
            .optional()?)
    }

    pub fn list_briefs(&self) -> Result<Vec<Brief>> {
        let ws = self.workspace.clone();
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM feed ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| row_to_brief(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Paginated brief list, newest first, optionally unread-only.
    /// `limit <= 0` means "no limit".
    pub fn list_briefs_page(
        &self,
        unread_only: bool,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Brief>> {
        let ws = self.workspace.clone();
        let lim = if limit <= 0 { -1 } else { limit };
        let off = offset.max(0);
        let sql = if unread_only {
            "SELECT * FROM feed WHERE read_at IS NULL ORDER BY created_at DESC LIMIT ?1 OFFSET ?2"
        } else {
            "SELECT * FROM feed ORDER BY created_at DESC LIMIT ?1 OFFSET ?2"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![lim, off], |r| row_to_brief(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Total brief count (all or unread-only), for pagination headers.
    pub fn count_briefs(&self, unread_only: bool) -> Result<i64> {
        let sql = if unread_only {
            "SELECT COUNT(*) FROM feed WHERE read_at IS NULL"
        } else {
            "SELECT COUNT(*) FROM feed"
        };
        Ok(self.conn.query_row(sql, [], |r| r.get(0))?)
    }

    // ---- approvals ------------------------------------------------------

    pub fn upsert_approval(&self, a: &ApprovalRequest) -> Result<()> {
        self.conn.execute(
            "INSERT INTO approvals (id,actuator,payload,state,draft,reason,source,feedback,created_at,decided_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(id) DO UPDATE SET
               actuator=?2, payload=?3, state=?4, draft=?5, reason=?6, source=?7, feedback=?8, decided_at=?10",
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
                a.decided_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_approval(&self, id: &str) -> Result<Option<ApprovalRequest>> {
        let ws = self.workspace.clone();
        let row = self
            .conn
            .query_row("SELECT * FROM approvals WHERE id=?1", params![id], |r| {
                row_to_approval(r, &ws)
            })
            .optional()?;
        Ok(row)
    }

    pub fn list_approvals(&self, only_pending: bool) -> Result<Vec<ApprovalRequest>> {
        let ws = self.workspace.clone();
        let sql = if only_pending {
            "SELECT * FROM approvals WHERE state='pending' ORDER BY created_at"
        } else {
            "SELECT * FROM approvals ORDER BY created_at"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| row_to_approval(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Paginated approval list, newest first. `limit <= 0` means "no limit".
    pub fn list_approvals_page(
        &self,
        only_pending: bool,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<ApprovalRequest>> {
        let ws = self.workspace.clone();
        let lim = if limit <= 0 { -1 } else { limit };
        let off = offset.max(0);
        let sql = if only_pending {
            "SELECT * FROM approvals WHERE state='pending' ORDER BY created_at DESC LIMIT ?1 OFFSET ?2"
        } else {
            "SELECT * FROM approvals ORDER BY created_at DESC LIMIT ?1 OFFSET ?2"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![lim, off], |r| row_to_approval(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Total approval count (pending-only or all), for pagination headers.
    pub fn count_approvals(&self, only_pending: bool) -> Result<i64> {
        let sql = if only_pending {
            "SELECT COUNT(*) FROM approvals WHERE state='pending'"
        } else {
            "SELECT COUNT(*) FROM approvals"
        };
        Ok(self.conn.query_row(sql, [], |r| r.get(0))?)
    }

    // ---- workflows ------------------------------------------------------

    pub fn upsert_workflow(&self, w: &Workflow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO workflows (id,name,command,args,agent_ref,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET
               name=?2, command=?3, args=?4, agent_ref=?5, updated_at=?7",
            params![
                w.id,
                w.name,
                w.command,
                serde_json::to_string(&w.args)?,
                w.agent_ref,
                w.created_at,
                w.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_workflow(&self, id: &str) -> Result<bool> {
        let n = self
            .conn
            .execute("DELETE FROM workflows WHERE id=?1", params![id])?;
        Ok(n > 0)
    }

    pub fn get_workflow(&self, id: &str) -> Result<Option<Workflow>> {
        let ws = self.workspace.clone();
        Ok(self
            .conn
            .query_row("SELECT * FROM workflows WHERE id=?1", params![id], |r| {
                row_to_workflow(r, &ws)
            })
            .optional()?)
    }

    pub fn list_workflows(&self) -> Result<Vec<Workflow>> {
        let ws = self.workspace.clone();
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM workflows ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| row_to_workflow(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Is any schedule pointing at this workflow? Used to block deletes that
    /// would orphan a schedule.
    pub fn workflow_in_use(&self, id: &str) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM schedules WHERE workflow_id=?1",
            params![id],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    // ---- schedules ------------------------------------------------------

    pub fn upsert_schedule(&self, s: &Schedule) -> Result<()> {
        self.conn.execute(
            "INSERT INTO schedules (id,name,spec,workflow_id,agent_ref,enabled,wake,last_run,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
               name=?2, spec=?3, workflow_id=?4, agent_ref=?5, enabled=?6, wake=?7, last_run=?8",
            params![
                s.id,
                s.name,
                serde_json::to_string(&s.spec)?,
                s.workflow_id,
                s.agent_ref,
                s.enabled as i64,
                s.wake as i64,
                s.last_run,
                s.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_schedule(&self, id: &str) -> Result<bool> {
        let n = self
            .conn
            .execute("DELETE FROM schedules WHERE id=?1", params![id])?;
        Ok(n > 0)
    }

    pub fn list_schedules(&self) -> Result<Vec<Schedule>> {
        let ws = self.workspace.clone();
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM schedules ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| row_to_schedule(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---- cursors --------------------------------------------------------

    pub fn upsert_cursor(&self, c: &SensorCursor) -> Result<()> {
        self.conn.execute(
            "INSERT INTO cursors (kind,scope_key,last_seen,updated_at)
             VALUES (?1,?2,?3,?4)
             ON CONFLICT(kind,scope_key) DO UPDATE SET last_seen=?3, updated_at=?4",
            params![c.kind.as_str(), c.scope_key, c.last_seen, c.updated_at],
        )?;
        Ok(())
    }

    pub fn get_cursor(&self, kind: SensorKind, scope_key: &str) -> Result<Option<SensorCursor>> {
        let ws = self.workspace.clone();
        let row = self
            .conn
            .query_row(
                "SELECT * FROM cursors WHERE kind=?1 AND scope_key=?2",
                params![kind.as_str(), scope_key],
                |r| row_to_cursor(r, &ws),
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_cursors(&self) -> Result<Vec<SensorCursor>> {
        let ws = self.workspace.clone();
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM cursors ORDER BY scope_key")?;
        let rows = stmt.query_map([], |r| row_to_cursor(r, &ws))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // ---- config kv ------------------------------------------------------

    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO config (key,value) VALUES (?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=?2",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_config(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM config WHERE key=?1", params![key], |r| {
                r.get::<_, String>(0)
            })
            .optional()?)
    }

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

/// Convert a pre-workflows `schedules` table (inline `command`/`args`) into the
/// workflow model: extract one workflow per schedule and rewrite the table to
/// reference it via `workflow_id`. Idempotent — a no-op once migrated (detected
/// by the absence of the legacy `command` column).
fn migrate_legacy_schedules(conn: &Connection) -> Result<()> {
    let legacy: bool = conn
        .prepare("SELECT 1 FROM pragma_table_info('schedules') WHERE name='command'")?
        .exists([])?;
    if !legacy {
        return Ok(());
    }
    // Ensure add-on columns exist so the read below never fails on very old DBs.
    let _ = conn.execute(
        "ALTER TABLE schedules ADD COLUMN args TEXT NOT NULL DEFAULT '[]'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE schedules ADD COLUMN wake INTEGER NOT NULL DEFAULT 0",
        [],
    );
    conn.execute_batch(
        "CREATE TABLE schedules_v2 (
            id          TEXT PRIMARY KEY,
            name        TEXT NOT NULL,
            spec        TEXT NOT NULL,
            workflow_id TEXT NOT NULL,
            agent_ref   TEXT,
            enabled     INTEGER NOT NULL DEFAULT 1,
            wake        INTEGER NOT NULL DEFAULT 0,
            last_run    INTEGER,
            created_at  INTEGER NOT NULL
        );",
    )?;
    // (id, name, spec, command, args, enabled, wake, last_run, created_at)
    type LegacyRow = (
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
        Option<i64>,
        i64,
    );
    let rows: Vec<LegacyRow> = {
        let mut stmt = conn.prepare(
            "SELECT id,name,spec,command,args,enabled,wake,last_run,created_at FROM schedules",
        )?;
        let v = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get::<_, Option<String>>(4)?
                        .unwrap_or_else(|| "[]".into()),
                    r.get(5)?,
                    r.get::<_, Option<i64>>(6)?.unwrap_or(0),
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        v
    };
    for (id, name, spec, command, args, enabled, wake, last_run, created_at) in rows {
        let wf_id = new_id("wf");
        conn.execute(
            "INSERT INTO workflows (id,name,command,args,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?5)",
            params![wf_id, name, command, args, created_at],
        )?;
        conn.execute(
            "INSERT INTO schedules_v2 (id,name,spec,workflow_id,enabled,wake,last_run,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, name, spec, wf_id, enabled, wake, last_run, created_at],
        )?;
    }
    conn.execute_batch("DROP TABLE schedules; ALTER TABLE schedules_v2 RENAME TO schedules;")?;
    Ok(())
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

// ---- row mappers --------------------------------------------------------

fn row_to_task(r: &rusqlite::Row, ws: &WorkspaceId) -> Task {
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

fn row_to_brief(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Brief> {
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

fn row_to_approval(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<ApprovalRequest> {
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

fn row_to_schedule(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Schedule> {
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

fn row_to_workflow(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<Workflow> {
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

fn row_to_cursor(r: &rusqlite::Row, ws: &WorkspaceId) -> rusqlite::Result<SensorCursor> {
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

fn state_str(s: TaskState) -> &'static str {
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
fn state_placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

/// State enums as bindable text values, for an `IN (…)` clause.
fn state_binds(states: &[TaskState]) -> Vec<SqlValue> {
    states
        .iter()
        .map(|s| SqlValue::Text(state_str(*s).to_string()))
        .collect()
}

fn approval_state_str(s: ApprovalState) -> &'static str {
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

/// Convenience: stamp `now()` on a freshly-built brief (unread).
pub fn new_brief(
    workspace: &WorkspaceId,
    title: impl Into<String>,
    body: impl Into<String>,
    source: impl Into<String>,
    tags: Vec<String>,
) -> Brief {
    Brief {
        id: crate::util::new_id("brief"),
        workspace: workspace.clone(),
        title: title.into(),
        body: body.into(),
        source: source.into(),
        tags,
        read_at: None,
        created_at: now(),
    }
}

/// Convenience: stamp `now()` on a freshly-built task.
pub fn new_task(
    workspace: &WorkspaceId,
    title: impl Into<String>,
    detail: impl Into<String>,
    source: impl Into<String>,
    auto: bool,
) -> Task {
    let ts = now();
    Task {
        id: crate::util::new_id("task"),
        workspace: workspace.clone(),
        title: title.into(),
        detail: detail.into(),
        state: TaskState::Open,
        source: source.into(),
        auto,
        created_at: ts,
        updated_at: ts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    /// A pre-workflows DB (inline schedule command/args) migrates on open: each
    /// schedule becomes a workflow + a reference, preserving name/spec/last_run.
    #[test]
    fn legacy_schedules_migrate_to_workflows() {
        let repo = tempdir().unwrap();
        let db_path = WorkspaceStore::db_path(repo.path());
        std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();

        // Hand-build a legacy DB: schedules carry the prompt inline, no workflows.
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE schedules (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, spec TEXT NOT NULL,
                    command TEXT NOT NULL, args TEXT NOT NULL DEFAULT '[]',
                    enabled INTEGER NOT NULL DEFAULT 1, wake INTEGER NOT NULL DEFAULT 0,
                    last_run INTEGER, created_at INTEGER NOT NULL
                );",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO schedules (id,name,spec,command,args,enabled,wake,last_run,created_at)
                 VALUES ('sch-1','nightly','{\"every_minutes\":{\"minutes\":60}}',
                         'do the nightly thing','[\"--flag\"]',1,0,42,100)",
                [],
            )
            .unwrap();
        }

        let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();

        let workflows = store.list_workflows().unwrap();
        assert_eq!(workflows.len(), 1, "one workflow extracted");
        let wf = &workflows[0];
        assert_eq!(wf.name, "nightly");
        assert_eq!(wf.command, "do the nightly thing");
        assert_eq!(wf.args, vec!["--flag".to_string()]);

        let schedules = store.list_schedules().unwrap();
        assert_eq!(schedules.len(), 1);
        let s = &schedules[0];
        assert_eq!(s.id, "sch-1");
        assert_eq!(s.name, "nightly");
        assert_eq!(s.workflow_id, wf.id, "schedule references the new workflow");
        assert_eq!(s.last_run, Some(42), "last_run preserved");
        assert_eq!(s.spec.expr, "*/60 * * * *");

        // Re-opening is idempotent — no duplicate workflow.
        drop(store);
        let store2 = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();
        assert_eq!(store2.list_workflows().unwrap().len(), 1);
        assert_eq!(store2.list_schedules().unwrap().len(), 1);
    }

    /// A fresh checkout whose git-text `schedules.json` predates workflows (no
    /// `workflow_id`, inline command/args, no `workflows.json`) rebuilds the DB
    /// with a synthesized workflow per schedule.
    #[test]
    fn legacy_text_state_imports_with_workflows() {
        let repo = tempdir().unwrap();
        let dir = WorkspaceStore::state_dir(repo.path());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("schedules.json"),
            r#"[{"id":"sch-9","name":"weekly","spec":{"daily_at":{"hour":3,"minute":30}},
                "command":"sweep the repo","args":["--yolo"],"enabled":true,"wake":false,
                "last_run":null,"created_at":7}]"#,
        )
        .unwrap();

        // No working DB yet → open() rebuilds it from text via import_text.
        let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();

        let workflows = store.list_workflows().unwrap();
        assert_eq!(workflows.len(), 1);
        assert_eq!(workflows[0].command, "sweep the repo");
        assert_eq!(workflows[0].args, vec!["--yolo".to_string()]);

        let schedules = store.list_schedules().unwrap();
        assert_eq!(schedules.len(), 1);
        assert_eq!(schedules[0].workflow_id, workflows[0].id);
        assert_eq!(schedules[0].spec.expr, "30 3 * * *");
    }
}
