use warren_types::{Agent, AgentKind, CustomLaunch, Workspace};

use crate::error::{Error, Result};

use super::Registry;

impl Registry {
    // ---- agents ---------------------------------------------------------

    pub fn list_agents(&self) -> &[Agent] {
        &self.file.agents
    }

    pub fn get_agent(&self, id: &str) -> Result<&Agent> {
        self.file
            .agents
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| Error::Invalid(format!("unknown agent '{id}'")))
    }

    /// The default agent, if one is set (else the first registered agent).
    pub fn default_agent(&self) -> Option<&Agent> {
        self.file
            .agents
            .iter()
            .find(|a| a.is_default)
            .or_else(|| self.file.agents.first())
    }

    /// Register a new agent. The first agent added becomes the default.
    /// `custom` carries the launch knobs for [`AgentKind::Custom`] agents; it is
    /// ignored (and defaulted away) for built-in kinds.
    pub fn add_agent(
        &mut self,
        id: &str,
        display_name: &str,
        kind: AgentKind,
        command: &str,
        custom: Option<CustomLaunch>,
    ) -> Result<Agent> {
        let id = id.trim();
        if id.is_empty() {
            return Err(Error::Invalid("agent id is empty".into()));
        }
        if self.file.agents.iter().any(|a| a.id == id) {
            return Err(Error::Invalid(format!("agent '{id}' already exists")));
        }
        let command = command.trim();
        if kind == AgentKind::Custom && command.is_empty() {
            return Err(Error::Invalid(
                "a custom agent needs a launch command".into(),
            ));
        }
        let agent = Agent {
            id: id.to_string(),
            display_name: if display_name.trim().is_empty() {
                kind.label().to_string()
            } else {
                display_name.trim().to_string()
            },
            kind,
            command: if command.is_empty() {
                kind.default_command().to_string()
            } else {
                command.to_string()
            },
            is_default: self.file.agents.is_empty(),
            custom: (kind == AgentKind::Custom).then(|| custom.unwrap_or_default()),
        };
        self.file.agents.push(agent.clone());
        self.save()?;
        Ok(agent)
    }

    pub fn remove_agent(&mut self, id: &str) -> Result<()> {
        if self
            .file
            .workspaces
            .iter()
            .any(|w| w.agent_ref.as_deref() == Some(id))
        {
            return Err(Error::Invalid(format!(
                "agent '{id}' is still used by a workspace"
            )));
        }
        let was_default = self.file.agents.iter().any(|a| a.id == id && a.is_default);
        let before = self.file.agents.len();
        self.file.agents.retain(|a| a.id != id);
        if self.file.agents.len() == before {
            return Err(Error::Invalid(format!("unknown agent '{id}'")));
        }
        // Promote a new default if we removed the default one.
        if was_default {
            if let Some(first) = self.file.agents.first_mut() {
                first.is_default = true;
            }
        }
        self.save()
    }

    /// Update an existing agent's display name, command, and (for Custom agents)
    /// launch knobs. Empty name/command fall back to the kind's defaults; `custom`
    /// of `None` leaves the existing launch config untouched. Id and kind are
    /// immutable.
    pub fn update_agent(
        &mut self,
        id: &str,
        display_name: &str,
        command: &str,
        custom: Option<CustomLaunch>,
    ) -> Result<Agent> {
        let kind = match self.file.agents.iter().find(|a| a.id == id) {
            Some(a) => a.kind,
            None => return Err(Error::Invalid(format!("unknown agent '{id}'"))),
        };
        let display_name = display_name.trim();
        let command = command.trim();
        if kind == AgentKind::Custom && command.is_empty() {
            return Err(Error::Invalid(
                "a custom agent needs a launch command".into(),
            ));
        }
        let agent = {
            // Safe: we just confirmed the agent exists above.
            let a = self.file.agents.iter_mut().find(|a| a.id == id).unwrap();
            a.display_name = if display_name.is_empty() {
                kind.label().to_string()
            } else {
                display_name.to_string()
            };
            a.command = if command.is_empty() {
                kind.default_command().to_string()
            } else {
                command.to_string()
            };
            if kind == AgentKind::Custom {
                if let Some(c) = custom {
                    a.custom = Some(c);
                }
            }
            a.clone()
        };
        self.save()?;
        Ok(agent)
    }

    /// Mark one agent as the default (clears the flag on all others).
    pub fn set_default_agent(&mut self, id: &str) -> Result<()> {
        if !self.file.agents.iter().any(|a| a.id == id) {
            return Err(Error::Invalid(format!("unknown agent '{id}'")));
        }
        for a in &mut self.file.agents {
            a.is_default = a.id == id;
        }
        self.save()
    }

    /// Resolve a workspace's agent: explicit `agent_ref`, else the default agent.
    /// `None` when no agents are registered (the runner then falls back to a bare
    /// `claude`, which is Claude Code — see [`Registry::agent_kind`]).
    fn resolve_agent(&self, ws: &Workspace) -> Option<&Agent> {
        ws.agent_ref
            .as_deref()
            .and_then(|id| self.file.agents.iter().find(|a| a.id == id))
            .or_else(|| self.default_agent())
    }

    /// Resolve the launch command for a workspace's agent (explicit ref, else
    /// the default agent, else the `claude` fallback so a run never dead-ends).
    pub fn agent_command(&self, ws: &Workspace) -> String {
        self.resolve_agent(ws)
            .map(|a| a.command.clone())
            .unwrap_or_else(|| "claude".to_string())
    }

    /// The kind of a workspace's resolved agent. Falls back to `ClaudeCode` to
    /// match [`Registry::agent_command`]'s bare-`claude` fallback, so the runner
    /// can gate Claude-specific launch flags (`--session-id`, `--name`) on it.
    pub fn agent_kind(&self, ws: &Workspace) -> AgentKind {
        self.resolve_agent(ws)
            .map(|a| a.kind)
            .unwrap_or(AgentKind::ClaudeCode)
    }

    /// Resolve the [`Agent`] that should run, honoring an explicit override id
    /// (e.g. a workflow's or schedule's `agent_ref`) first, then the workspace's
    /// agent, then a synthetic bare-`claude` so a run never dead-ends. The
    /// returned value is owned so callers (the runner) get command + kind +
    /// custom config together.
    ///
    /// `overrides` is tried in order; the first id that names a registered agent
    /// wins. This lets a schedule override a workflow override a workspace.
    pub fn resolve_run_agent(&self, ws: &Workspace, overrides: &[Option<&str>]) -> Agent {
        for id in overrides.iter().flatten() {
            if let Some(a) = self.file.agents.iter().find(|a| &a.id == id) {
                return a.clone();
            }
        }
        self.resolve_agent(ws).cloned().unwrap_or_else(|| Agent {
            id: "claude".into(),
            display_name: AgentKind::ClaudeCode.label().into(),
            kind: AgentKind::ClaudeCode,
            command: AgentKind::ClaudeCode.default_command().into(),
            is_default: false,
            custom: None,
        })
    }
}
