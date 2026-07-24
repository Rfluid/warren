use super::*;

impl AppState {
    // ---- workspaces (F1) ------------------------------------------------

    pub fn add_workspace(&mut self, id: String, path: String, name: String, remote: String) {
        if id.trim().is_empty() || path.trim().is_empty() {
            return self.fail("workspace id and path are required");
        }
        let id = id.trim().to_string();
        let path = path.trim().to_string();
        let name = if name.trim().is_empty() {
            id.clone()
        } else {
            name.trim().to_string()
        };
        let remote = {
            let r = remote.trim();
            (!r.is_empty()).then(|| r.to_string())
        };
        let agent = self.ws_form_agent.clone();
        let new_id = id.clone();
        self.act(move |eng| {
            let w = eng.add_workspace(&id, &name, &path, agent.as_deref(), remote)?;
            Ok(format!("Added workspace '{}' at {}", w.id, w.repo_path))
        });
        if !self.status_is_error {
            self.selected = Some(new_id);
            self.workspace_form_open = false;
            self.reload();
        }
    }

    pub fn remove_workspace(&mut self, id: String) {
        self.act(move |eng| {
            eng.remove_workspace(&id)?;
            Ok(format!(
                "Removed '{id}' from registry (folder left on disk)"
            ))
        });
    }

    // ---- agents ---------------------------------------------------------

    /// Register a new agent backend. `command` empty → the kind's default.
    pub fn add_agent(&mut self, id: String, name: String, command: String) {
        if id.trim().is_empty() {
            return self.fail("agent id is required");
        }
        let id = id.trim().to_string();
        let name = name.trim().to_string();
        let command = command.trim().to_string();
        let kind = self.agent_form_kind;
        let custom = (kind == AgentKind::Custom).then(|| self.agent_form_custom());
        self.act(move |eng| {
            let a = eng.add_agent(&id, &name, kind, &command, custom)?;
            Ok(format!("Added agent '{}' ({})", a.id, a.command))
        });
        if !self.status_is_error {
            self.agent_form_open = false;
            self.reload();
        }
    }

    /// The [`CustomLaunch`] config from the add/edit-agent form's knobs.
    fn agent_form_custom(&self) -> CustomLaunch {
        CustomLaunch {
            interactive: self.agent_form_interactive,
            prompt: self.agent_form_prompt.clone(),
        }
    }

    /// Begin editing an agent's name + command (loads into the edit fields).
    /// Seeds the custom-launch knobs from the agent so the form reflects it.
    pub fn begin_edit_agent(&mut self, id: String) {
        if let Some(c) = self
            .agents
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.custom_launch())
        {
            self.agent_form_interactive = c.interactive;
            self.agent_form_prompt = c.prompt;
        }
        self.editing_agent_id = Some(id);
    }

    pub fn cancel_edit_agent(&mut self) {
        self.editing_agent_id = None;
    }

    /// Persist edits to an agent's display name and command. The id and kind
    /// are immutable; empty values fall back to the kind's defaults.
    pub fn update_agent(&mut self, id: String, name: String, command: String) {
        let name = name.trim().to_string();
        let command = command.trim().to_string();
        let id2 = id.clone();
        // Only a Custom agent carries launch knobs to update.
        let custom = self
            .agents
            .iter()
            .find(|a| a.id == id)
            .filter(|a| a.kind == AgentKind::Custom)
            .map(|_| self.agent_form_custom());
        self.act(move |eng| {
            let a = eng.update_agent(&id2, &name, &command, custom)?;
            Ok(format!("Updated agent '{}' ({})", a.id, a.command))
        });
        if !self.status_is_error {
            self.editing_agent_id = None;
            self.reload();
        }
    }

    pub fn remove_agent(&mut self, id: String) {
        self.act(move |eng| {
            eng.remove_agent(&id)?;
            Ok(format!("Removed agent '{id}'"))
        });
        if !self.status_is_error {
            self.reload();
        }
    }

    pub fn set_default_agent(&mut self, id: String) {
        self.act(move |eng| {
            eng.set_default_agent(&id)?;
            Ok(format!("'{id}' is now the default agent"))
        });
        if !self.status_is_error {
            self.reload();
        }
    }

    /// Resolve the selected workspace's folder + interactive launch command.
    /// The command is the agent's launch snippet with no `-p` flag, so running
    /// it in a terminal at the folder gives a full interactive session.
    #[allow(dead_code)]
    pub fn workspace_launch(&self) -> Option<(String, String)> {
        let w = self.current()?;
        let command = self.engine.registry().agent_command(w);
        Some((w.repo_path.clone(), command))
    }

    /// Open the selected workspace folder in the OS file manager.
    #[allow(dead_code)]
    pub fn reveal_workspace(&mut self) {
        let path = match self.current() {
            Some(w) => w.repo_path.clone(),
            None => return self.fail("no workspace selected"),
        };
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        match std::process::Command::new(opener).arg(&path).spawn() {
            Ok(_) => self.note(format!("Opened {path} in file manager")),
            Err(e) => self.fail(format!("could not open file manager (`{opener}`): {e}")),
        }
    }
}
