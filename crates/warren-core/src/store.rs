//! Per-workspace durable store.
//!
//! Working store is SQLite at `<repo>/.warren/state.db` (gitignored). Durable
//! state is **git-synced as text** (D1=b, see `docs/engineering/data-model.md`): every commit
//! exports the durable tables to diffable JSON under `<repo>/state/` and those
//! files are what git tracks. On a fresh checkout / pull the `.db` is rebuilt by
//! [`WorkspaceStore::import_text`]. The DB itself never enters git.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use warren_types::{
    ApprovalRequest, ApprovalState, Schedule, ScheduleSpec, SensorCursor, SensorKind, Task,
    TaskState, WorkspaceId,
};

use crate::error::Result;
use crate::util::now;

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
CREATE TABLE IF NOT EXISTS schedules (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    spec        TEXT NOT NULL,
    command     TEXT NOT NULL,
    args        TEXT NOT NULL DEFAULT '[]',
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
        // Migration for DBs created before schedules carried agent args.
        let _ = conn.execute(
            "ALTER TABLE schedules ADD COLUMN args TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        // Migration for DBs created before the RTC-wake toggle.
        let _ = conn.execute(
            "ALTER TABLE schedules ADD COLUMN wake INTEGER NOT NULL DEFAULT 0",
            [],
        );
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
    /// `limit <= 0` means "no limit". Used by the CLI/MCP for bounded reads.
    pub fn list_tasks_page(
        &self,
        state: Option<TaskState>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Task>> {
        let ws = self.workspace.clone();
        let lim = if limit <= 0 { -1 } else { limit };
        let off = offset.max(0);
        let rows = match state {
            Some(s) => {
                let mut stmt = self.conn.prepare(
                    "SELECT * FROM tasks WHERE state=?1 ORDER BY created_at DESC LIMIT ?2 OFFSET ?3",
                )?;
                let v = stmt
                    .query_map(params![state_str(s), lim, off], |r| Ok(row_to_task(r, &ws)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                v
            }
            None => {
                let mut stmt = self
                    .conn
                    .prepare("SELECT * FROM tasks ORDER BY created_at DESC LIMIT ?1 OFFSET ?2")?;
                let v = stmt
                    .query_map(params![lim, off], |r| Ok(row_to_task(r, &ws)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                v
            }
        };
        Ok(rows)
    }

    /// Total task count, optionally filtered by state (for pagination headers).
    pub fn count_tasks(&self, state: Option<TaskState>) -> Result<i64> {
        let n = match state {
            Some(s) => self.conn.query_row(
                "SELECT COUNT(*) FROM tasks WHERE state=?1",
                params![state_str(s)],
                |r| r.get(0),
            )?,
            None => self
                .conn
                .query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))?,
        };
        Ok(n)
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

    // ---- schedules ------------------------------------------------------

    pub fn upsert_schedule(&self, s: &Schedule) -> Result<()> {
        self.conn.execute(
            "INSERT INTO schedules (id,name,spec,command,args,enabled,wake,last_run,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
               name=?2, spec=?3, command=?4, args=?5, enabled=?6, wake=?7, last_run=?8",
            params![
                s.id,
                s.name,
                serde_json::to_string(&s.spec)?,
                s.command,
                serde_json::to_string(&s.args)?,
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
        write_json(&dir.join("approvals.json"), &self.list_approvals(false)?)?;
        write_json(&dir.join("schedules.json"), &self.list_schedules()?)?;
        write_json(&dir.join("cursors.json"), &self.list_cursors()?)?;
        Ok(())
    }

    /// Rebuild the SQLite tables from the text state (used on fresh checkout/pull).
    pub fn import_text(&mut self) -> Result<()> {
        let dir = Self::state_dir(&self.repo_path);
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM tasks; DELETE FROM approvals; DELETE FROM schedules; DELETE FROM cursors;",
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
        for s in read_json::<Schedule>(&dir.join("schedules.json"))? {
            tx.execute(
                "INSERT INTO schedules (id,name,spec,command,enabled,wake,last_run,created_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    s.id,
                    s.name,
                    serde_json::to_string(&s.spec)?,
                    s.command,
                    s.enabled as i64,
                    s.wake as i64,
                    s.last_run,
                    s.created_at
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
    Ok(Schedule {
        id: r.get("id")?,
        workspace: ws.clone(),
        name: r.get("name")?,
        spec: serde_json::from_str::<ScheduleSpec>(&spec_str)
            .unwrap_or(ScheduleSpec::EveryMinutes { minutes: 60 }),
        command: r.get("command")?,
        args: serde_json::from_str(&r.get::<_, String>("args").unwrap_or_else(|_| "[]".into()))
            .unwrap_or_default(),
        enabled: r.get::<_, i64>("enabled")? != 0,
        wake: r.get::<_, i64>("wake").unwrap_or(0) != 0,
        last_run: r.get("last_run")?,
        created_at: r.get("created_at")?,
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
