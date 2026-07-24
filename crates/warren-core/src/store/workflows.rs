use rusqlite::{params, OptionalExtension};
use warren_types::{Schedule, Workflow};

use crate::error::Result;

use super::rows::{row_to_schedule, row_to_workflow};
use super::WorkspaceStore;

impl WorkspaceStore {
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
}
