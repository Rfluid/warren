use super::*;

impl AppState {
    // ---- sync (F8) ------------------------------------------------------

    pub fn commit(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let committed = eng.commit(&ws, "chore: warren snapshot (ui)")?;
            Ok(if committed {
                "Committed workspace snapshot.".into()
            } else {
                "Nothing to commit.".into()
            })
        });
    }

    pub fn push(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.push(&ws)?;
            Ok("Pushed to remote.".into())
        });
    }

    pub fn pull(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.pull(&ws)?;
            Ok("Pulled + rebuilt working db.".into())
        });
    }

    /// One-shot git status for the selected workspace (for the health panel).
    pub fn sync_status(&self) -> String {
        let Some(ws) = self.selected.as_ref() else {
            return "no workspace".into();
        };
        self.engine
            .sync_status(ws)
            .unwrap_or_else(|e| format!("status error: {e}"))
    }

    // ---- integrations ---------------------------------------------------

    /// Re-probe every integration's two-layer health for the selected workspace.
    pub fn refresh_integrations(&mut self) {
        let Some(ws) = self.selected.clone() else {
            self.integration_health.clear();
            return self.fail("no workspace selected");
        };
        match self.engine.integration_health_all(&ws) {
            Ok(h) => {
                self.integration_health = h;
                self.note("Integration health refreshed.");
            }
            Err(e) => self.fail(format!("integration health: {e}")),
        }
    }

    /// Run a lifecycle op (Up/Down/Start/Stop/Restart) on one integration, then
    /// re-probe. `Status` just re-probes that integration's row.
    pub fn integration_op(&mut self, op: LifecycleOp, id: String) {
        let Some(ws) = self.selected.clone() else {
            return self.fail("no workspace selected");
        };
        let outcome = match op {
            LifecycleOp::Up => self
                .engine
                .integration_up(&ws, &id)
                .map(|_| format!("Spawned '{id}'.")),
            LifecycleOp::Down => self
                .engine
                .integration_down(&ws, &id)
                .map(|_| format!("Took '{id}' down (container removed).")),
            LifecycleOp::Start => self
                .engine
                .integration_start(&ws, &id)
                .map(|_| format!("Resumed '{id}'.")),
            LifecycleOp::Stop => self
                .engine
                .integration_stop(&ws, &id)
                .map(|_| format!("Suspended '{id}' (container kept).")),
            LifecycleOp::Restart => self
                .engine
                .integration_restart(&ws, &id)
                .map(|_| format!("Restarted '{id}'.")),
            LifecycleOp::Status => self.engine.integration_health(&ws, &id).map(|h| h.detail),
        };
        match outcome {
            Ok(msg) => {
                if let Ok(h) = self.engine.integration_health_all(&ws) {
                    self.integration_health = h;
                }
                self.note(msg);
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
}
