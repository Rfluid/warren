use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, OptionalExtension};
use warren_types::{Task, TaskState};

use crate::error::Result;

use super::rows::{row_to_task, state_binds, state_placeholders, state_str};
use super::WorkspaceStore;

impl WorkspaceStore {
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
}
