//! Per-workspace durable store.
//!
//! Working store is SQLite at `<repo>/.warren/state.db` (gitignored). Durable
//! state is **git-synced as text** (D1=b, see `docs/engineering/data-model.md`): every commit
//! exports the durable tables to diffable JSON under `<repo>/state/` and those
//! files are what git tracks. On a fresh checkout / pull the `.db` is rebuilt by
//! [`WorkspaceStore::import_text`]. The DB itself never enters git.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use warren_types::{Brief, Task, TaskState, WorkspaceId};

use crate::error::Result;
use crate::util::now;

mod approvals;
mod cursors;
mod feed;
mod migrate;
mod rows;
mod tasks;
mod text_sync;
mod workflows;

#[cfg(test)]
mod tests;

use migrate::migrate_legacy_schedules;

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
