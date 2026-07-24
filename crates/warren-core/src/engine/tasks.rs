use warren_types::{Brief, Task, TaskState};

use crate::error::{Error, Result};
use crate::store::{new_brief, new_task};
use crate::util::now;

use super::Engine;

impl Engine {
    // ---- tasks (F5) -----------------------------------------------------

    pub fn create_task(
        &self,
        ws: &str,
        title: &str,
        detail: &str,
        source: &str,
        auto: bool,
    ) -> Result<Task> {
        let store = self.store(ws)?;
        let t = new_task(&ws.to_string(), title, detail, source, auto);
        store.upsert_task(&t)?;
        Ok(t)
    }

    pub fn list_tasks(&self, ws: &str) -> Result<Vec<Task>> {
        self.store(ws)?.list_tasks()
    }

    pub fn get_task(&self, ws: &str, id: &str) -> Result<Task> {
        self.store(ws)?
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))
    }

    /// Paginated task list (newest first), filtered by state. `states` empty
    /// means every state; otherwise the union of those states. Returns
    /// `(page, total)`; `limit <= 0` means no limit.
    pub fn list_tasks_page(
        &self,
        ws: &str,
        states: &[TaskState],
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<Task>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_tasks_page(states, limit, offset)?,
            store.count_tasks(states)?,
        ))
    }

    pub fn set_task_state(&self, ws: &str, id: &str, state: TaskState) -> Result<Task> {
        let store = self.store(ws)?;
        let mut t = store
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))?;
        t.state = state;
        t.updated_at = now();
        store.upsert_task(&t)?;
        Ok(t)
    }

    /// Permanently delete a task. Errors if the id is unknown.
    pub fn delete_task(&self, ws: &str, id: &str) -> Result<()> {
        if !self.store(ws)?.delete_task(id)? {
            return Err(Error::TaskNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Toggle the per-task trust setting (F10). Outward sends still always gate.
    pub fn set_task_auto(&self, ws: &str, id: &str, auto: bool) -> Result<Task> {
        let store = self.store(ws)?;
        let mut t = store
            .get_task(id)?
            .ok_or_else(|| Error::TaskNotFound(id.to_string()))?;
        t.auto = auto;
        t.updated_at = now();
        store.upsert_task(&t)?;
        Ok(t)
    }

    // ---- feed (read-only briefs) ---------------------------------------

    /// Post a brief to the workspace feed. Internal work (no gate): a brief is
    /// something for the human to *read*, never an outward send.
    pub fn create_brief(
        &self,
        ws: &str,
        title: &str,
        body: &str,
        source: &str,
        tags: Vec<String>,
    ) -> Result<Brief> {
        let store = self.store(ws)?;
        let b = new_brief(&ws.to_string(), title, body, source, tags);
        store.upsert_brief(&b)?;
        Ok(b)
    }

    pub fn list_briefs(&self, ws: &str) -> Result<Vec<Brief>> {
        self.store(ws)?.list_briefs()
    }

    /// Paginated feed (newest first), optionally unread-only. Returns
    /// `(page, total)`; `limit <= 0` means no limit.
    pub fn list_briefs_page(
        &self,
        ws: &str,
        unread_only: bool,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<Brief>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_briefs_page(unread_only, limit, offset)?,
            store.count_briefs(unread_only)?,
        ))
    }

    pub fn get_brief(&self, ws: &str, id: &str) -> Result<Brief> {
        self.store(ws)?
            .get_brief(id)?
            .ok_or_else(|| Error::BriefNotFound(id.to_string()))
    }

    /// Revise a brief in place: only the given fields change, others are left
    /// untouched. `tags: Some(vec![])` clears tags; `None` leaves them as-is.
    pub fn edit_brief(
        &self,
        ws: &str,
        id: &str,
        title: Option<&str>,
        body: Option<&str>,
        source: Option<&str>,
        tags: Option<Vec<String>>,
    ) -> Result<Brief> {
        let store = self.store(ws)?;
        let mut b = store
            .get_brief(id)?
            .ok_or_else(|| Error::BriefNotFound(id.to_string()))?;
        if let Some(t) = title {
            b.title = t.to_string();
        }
        if let Some(bd) = body {
            b.body = bd.to_string();
        }
        if let Some(s) = source {
            b.source = s.to_string();
        }
        if let Some(tg) = tags {
            b.tags = tg;
        }
        store.upsert_brief(&b)?;
        Ok(b)
    }

    /// Mark a brief read (`read=true`, stamps now) or unread (`read=false`).
    pub fn set_brief_read(&self, ws: &str, id: &str, read: bool) -> Result<Brief> {
        let store = self.store(ws)?;
        let mut b = store
            .get_brief(id)?
            .ok_or_else(|| Error::BriefNotFound(id.to_string()))?;
        b.read_at = read.then(now);
        store.upsert_brief(&b)?;
        Ok(b)
    }

    /// Permanently delete a brief. Errors if the id is unknown.
    pub fn delete_brief(&self, ws: &str, id: &str) -> Result<()> {
        if !self.store(ws)?.delete_brief(id)? {
            return Err(Error::BriefNotFound(id.to_string()));
        }
        Ok(())
    }
}
