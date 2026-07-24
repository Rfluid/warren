use warren_types::{SensorBinding, SensorKind, Workspace};

use crate::error::Result;

use super::Engine;

impl Engine {
    // ---- workspaces (F1/F2) --------------------------------------------

    pub fn add_workspace(
        &mut self,
        id: &str,
        display_name: &str,
        repo_path: &str,
        agent_ref: Option<&str>,
        git_remote: Option<String>,
    ) -> Result<Workspace> {
        self.registry
            .add(id, display_name, repo_path, agent_ref, git_remote)
    }

    // ---- agents ---------------------------------------------------------

    pub fn list_agents(&self) -> &[warren_types::Agent] {
        self.registry.list_agents()
    }

    pub fn add_agent(
        &mut self,
        id: &str,
        display_name: &str,
        kind: warren_types::AgentKind,
        command: &str,
        custom: Option<warren_types::CustomLaunch>,
    ) -> Result<warren_types::Agent> {
        self.registry
            .add_agent(id, display_name, kind, command, custom)
    }

    pub fn update_agent(
        &mut self,
        id: &str,
        display_name: &str,
        command: &str,
        custom: Option<warren_types::CustomLaunch>,
    ) -> Result<warren_types::Agent> {
        self.registry
            .update_agent(id, display_name, command, custom)
    }

    pub fn remove_agent(&mut self, id: &str) -> Result<()> {
        self.registry.remove_agent(id)
    }

    pub fn set_default_agent(&mut self, id: &str) -> Result<()> {
        self.registry.set_default_agent(id)
    }

    pub fn list_workspaces(&self) -> &[Workspace] {
        self.registry.list()
    }

    pub fn get_workspace(&self, id: &str) -> Result<&Workspace> {
        self.registry.get(id)
    }

    pub fn remove_workspace(&mut self, id: &str) -> Result<()> {
        self.registry.remove(id)
    }

    pub fn bind_sensor(
        &mut self,
        id: &str,
        kind: SensorKind,
        scope: serde_json::Value,
    ) -> Result<()> {
        self.registry.add_sensor(id, SensorBinding { kind, scope })
    }
}
