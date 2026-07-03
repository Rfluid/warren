use rusqlite::{params, OptionalExtension};
use warren_types::ApprovalRequest;

use crate::error::Result;

use super::rows::{approval_state_str, row_to_approval};
use super::WorkspaceStore;

impl WorkspaceStore {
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
}
