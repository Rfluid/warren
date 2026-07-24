use super::*;

impl AppState {
    /// Begin editing an approval's draft (loads into the shared editor).
    pub fn begin_edit_draft(&mut self, id: String) {
        self.editing_draft_id = Some(id);
    }

    pub fn cancel_edit_draft(&mut self) {
        self.editing_draft_id = None;
    }

    pub fn approve(&mut self, id: String, edited_draft: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.editing_draft_id = None;
        self.act(move |eng| {
            let result = eng.approve(&ws, &id, edited_draft)?;
            Ok(format!("Approved {id} → {result}"))
        });
    }

    /// Persist an edited draft on a pending request *without* approving it. The
    /// request stays pending; the human can approve or reject it later.
    pub fn save_draft_edit(&mut self, id: String, draft: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.editing_draft_id = None;
        self.act(move |eng| {
            let a = eng.edit_approval(&ws, &id, Some(draft), None, None)?;
            Ok(format!("Saved draft for {} (still pending)", a.id))
        });
    }

    pub fn reject(&mut self, id: String) {
        self.reject_with(id, None)
    }

    /// Reject with optional feedback surfaced back to the agent (F11).
    pub fn reject_with(&mut self, id: String, feedback: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if self.editing_draft_id.as_deref() == Some(id.as_str()) {
            self.editing_draft_id = None;
        }
        self.act(move |eng| {
            eng.reject(&ws, &id, feedback)?;
            Ok(format!("Rejected {id}"))
        });
    }

    // ---- tasks (F5/F10) -------------------------------------------------

    pub fn add_task(&mut self, title: String, detail: String, checkpoint: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if title.trim().is_empty() {
            return self.fail("task title is required");
        }
        self.act(move |eng| {
            let t = eng.create_task(&ws, title.trim(), detail.trim(), "human", !checkpoint)?;
            Ok(format!("Created task {} — {}", t.id, t.title))
        });
        self.task_form_open = false;
        self.task_checkpoint = false;
    }

    /// Flip a task's detail between truncated and full text. Pure view state —
    /// no engine call.
    pub fn toggle_task_expanded(&mut self, id: String) {
        if !self.expanded_tasks.remove(&id) {
            self.expanded_tasks.insert(id);
        }
    }

    /// Flip a workflow's prompt between truncated and full text. Pure view state.
    pub fn toggle_workflow_expanded(&mut self, id: String) {
        if !self.expanded_workflows.remove(&id) {
            self.expanded_workflows.insert(id);
        }
    }

    pub fn set_markdown_raw(&mut self, key: String, raw: bool) {
        if raw {
            self.raw_markdown.insert(key);
        } else {
            self.raw_markdown.remove(&key);
        }
    }

    pub fn set_markdown_diagram_raw(&mut self, key: String, raw: bool) {
        if raw {
            self.raw_markdown_diagrams.insert(key);
        } else {
            self.raw_markdown_diagrams.remove(&key);
        }
    }

    pub fn set_task_state(&mut self, id: String, state: TaskState) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let t = eng.set_task_state(&ws, &id, state)?;
            Ok(format!("Task {} → {:?}", t.id, t.state))
        });
    }

    pub fn set_task_auto(&mut self, id: String, auto: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let t = eng.set_task_auto(&ws, &id, auto)?;
            Ok(format!(
                "Task {} trust → {}",
                t.id,
                if t.auto { "auto" } else { "checkpoint" }
            ))
        });
    }

    pub fn delete_task(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.delete_task(&ws, &id)?;
            Ok(format!("Deleted task {id}"))
        });
    }

    // ---- feed (read-only briefs) ---------------------------------------

    /// Flip a brief's body between truncated and full. Pure view state.
    pub fn toggle_brief_expanded(&mut self, id: String) {
        if !self.expanded_briefs.remove(&id) {
            self.expanded_briefs.insert(id);
        }
    }

    /// Mark a brief read (`read=true`) or unread (`read=false`).
    pub fn set_brief_read(&mut self, id: String, read: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let b = eng.set_brief_read(&ws, &id, read)?;
            Ok(format!(
                "Brief {} → {}",
                b.id,
                if b.read_at.is_some() {
                    "read"
                } else {
                    "unread"
                }
            ))
        });
    }

    pub fn add_brief(&mut self, title: String, body: String, tags: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if title.trim().is_empty() {
            return self.fail("brief title is required");
        }
        let (title, body) = (title.trim().to_string(), body.trim().to_string());
        let tags: Vec<String> = tags.split_whitespace().map(str::to_string).collect();
        self.act(move |eng| {
            let b = eng.create_brief(&ws, &title, &body, "human", tags)?;
            Ok(format!("Posted brief {} — {}", b.id, b.title))
        });
        self.brief_form_open = false;
    }

    pub fn update_brief(&mut self, id: String, title: String, body: String, tags: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if title.trim().is_empty() {
            return self.fail("brief title is required");
        }
        let (title, body) = (title.trim().to_string(), body.trim().to_string());
        let tags: Vec<String> = tags.split_whitespace().map(str::to_string).collect();
        self.act(move |eng| {
            let b = eng.edit_brief(&ws, &id, Some(&title), Some(&body), None, Some(tags))?;
            Ok(format!("Updated brief {} — {}", b.id, b.title))
        });
        self.editing_brief_id = None;
    }

    pub fn delete_brief(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.delete_brief(&ws, &id)?;
            Ok(format!("Deleted brief {id}"))
        });
    }

    // ---- workflows ------------------------------------------------------
}
