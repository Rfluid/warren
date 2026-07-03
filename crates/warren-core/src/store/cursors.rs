use rusqlite::{params, OptionalExtension};
use warren_types::{SensorCursor, SensorKind};

use crate::error::Result;

use super::rows::row_to_cursor;
use super::WorkspaceStore;

impl WorkspaceStore {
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
}
