use super::*;

impl AppState {
    /// Display name for a workflow id (for schedule rows). Falls back to the id
    /// if the workflow was deleted out from under the schedule.
    pub fn workflow_name(&self, id: &str) -> String {
        self.workflows
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.name.clone())
            .unwrap_or_else(|| format!("{id} (missing)"))
    }

    pub fn add_workflow(&mut self, name: String, command: String, args: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() || command.trim().is_empty() {
            return self.fail("workflow name and command are required");
        }
        let (name, command) = (name.trim().to_string(), command.trim().to_string());
        let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        let agent = self.wf_form_agent.clone();
        self.act(move |eng| {
            let w = eng.add_workflow(&ws, &name, &command, args, agent)?;
            Ok(format!("Added workflow {} — {}", w.id, w.name))
        });
        self.workflow_form_open = false;
        self.wf_form_agent = None;
    }

    pub fn update_workflow(&mut self, id: String, name: String, command: String, args: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() || command.trim().is_empty() {
            return self.fail("workflow name and command are required");
        }
        let (name, command) = (name.trim().to_string(), command.trim().to_string());
        let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        // Always pass the picked agent (Some(None) clears it to the workspace's).
        let agent = Some(self.edit_wf_agent.clone());
        self.act(move |eng| {
            let w =
                eng.update_workflow(&ws, &id, Some(&name), Some(&command), Some(args), agent)?;
            Ok(format!("Updated workflow {} — {}", w.id, w.name))
        });
        self.editing_workflow_id = None;
    }

    pub fn remove_workflow(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_workflow(&ws, &id)?;
            Ok(format!("Removed workflow {id}"))
        });
    }

    pub fn run_workflow(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let (w, result) = eng.run_workflow(&ws, &id)?;
            if result.success {
                match &result.tmux_session {
                    Some(tmux) => Ok(format!(
                        "Launched workflow {} — {} (attach: tmux attach -t {tmux})",
                        w.id, w.name
                    )),
                    None => Ok(format!("Launched workflow {} — {}", w.id, w.name)),
                }
            } else {
                Ok(format!("Workflow {} failed to launch.", w.name))
            }
        });
    }
}
