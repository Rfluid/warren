use rusqlite::{params, OptionalExtension};
use warren_types::Brief;

use crate::error::Result;

use super::rows::row_to_brief;
use super::WorkspaceStore;

impl WorkspaceStore {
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
}
