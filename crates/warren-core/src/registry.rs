//! Machine-local workspace registry + workspace folder scaffolding.
//!
//! The registry itself (which folders are workspaces, their credential refs and
//! remotes) is machine state, not workspace state, so it lives at
//! `$WARREN_HOME/registry.json` (default `~/.warren/`) and is NOT git-synced.
//! Per-workspace durable state lives inside each workspace folder (see [`crate::store`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use warren_types::{
    Agent, AgentKind, ApprovalPolicy, McpServer, SensorBinding, UpdateState, Workspace,
};

use crate::error::{Error, Result};
use crate::mcp_file;
use crate::store::WorkspaceStore;

mod agents;
mod mcp;
mod scaffold;

use scaffold::scaffold_workspace;

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryFile {
    workspaces: Vec<Workspace>,
    #[serde(default)]
    agents: Vec<Agent>,
    /// Desktop-app update-chip state (per-machine). See [`UpdateState`].
    #[serde(default)]
    update: UpdateState,
}

/// The machine-local registry of workspaces.
pub struct Registry {
    home: PathBuf,
    file: RegistryFile,
}

impl Registry {
    /// Resolve the warren home dir: `$WARREN_HOME`, else `~/.warren`.
    ///
    /// The home must be an absolute, stable location. We resolve `~` via
    /// [`dirs::home_dir`] (which reads `$HOME`, falling back to the passwd entry)
    /// rather than a cwd-relative `./.warren` — otherwise a process launched
    /// without `$HOME` (e.g. an agent-spawned `warren-mcp`) would silently create
    /// and read a *phantom* registry in whatever directory it happened to run in,
    /// shadowing the real one. If even that fails we use an unwritable absolute
    /// path so `open()` errors loudly instead of corrupting state.
    pub fn default_home() -> PathBuf {
        if let Some(h) = std::env::var_os("WARREN_HOME").filter(|h| !h.is_empty()) {
            return PathBuf::from(h);
        }
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/nonexistent"))
            .join(".warren")
    }

    /// Load the registry from `home` (creating an empty one if absent).
    pub fn open(home: impl AsRef<Path>) -> Result<Self> {
        let home = home.as_ref().to_path_buf();
        std::fs::create_dir_all(&home)?;
        let path = home.join("registry.json");
        let file = if path.exists() {
            serde_json::from_str(&std::fs::read_to_string(&path)?)?
        } else {
            RegistryFile::default()
        };
        let mut reg = Registry { home, file };
        // Seed a default Claude Code agent so a fresh install runs out of the box.
        if reg.file.agents.is_empty() {
            reg.file.agents.push(Agent {
                id: "claude".into(),
                display_name: "Claude Code".into(),
                kind: AgentKind::ClaudeCode,
                command: AgentKind::ClaudeCode.default_command().into(),
                is_default: true,
                custom: None,
            });
            reg.save()?;
        }
        reg.hydrate_mcp_servers()?;
        Ok(reg)
    }

    /// Populate each workspace's `mcp_servers` from its `.mcp.json` `warrenServers`
    /// (the source of truth). Legacy servers still stored in `registry.json` are
    /// migrated into `.mcp.json` once, then dropped (the field is
    /// `skip_serializing`, so the next `save` removes them).
    fn hydrate_mcp_servers(&mut self) -> Result<()> {
        let list: Vec<(String, PathBuf, Vec<McpServer>)> = self
            .file
            .workspaces
            .iter()
            .map(|w| {
                (
                    w.id.clone(),
                    PathBuf::from(&w.repo_path),
                    w.mcp_servers.clone(),
                )
            })
            .collect();
        let mut migrated = false;
        for (id, repo, legacy) in list {
            if repo.is_dir() && !legacy.is_empty() && mcp_file::load_servers(&repo, &id)?.is_empty()
            {
                for s in &legacy {
                    mcp_file::upsert_server(&repo, &id, s)?;
                }
                migrated = true;
            }
            let loaded = mcp_file::load_servers(&repo, &id)?;
            if let Ok(w) = self.get_mut(&id) {
                w.mcp_servers = loaded;
            }
        }
        if migrated {
            self.save()?;
        }
        Ok(())
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    fn save(&self) -> Result<()> {
        let path = self.home.join("registry.json");
        let mut s = serde_json::to_string_pretty(&self.file)?;
        s.push('\n');
        std::fs::write(path, s)?;
        Ok(())
    }

    pub fn list(&self) -> &[Workspace] {
        &self.file.workspaces
    }

    pub fn get(&self, id: &str) -> Result<&Workspace> {
        self.file
            .workspaces
            .iter()
            .find(|w| w.id == id)
            .ok_or_else(|| Error::WorkspaceNotFound(id.to_string()))
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut Workspace> {
        self.file
            .workspaces
            .iter_mut()
            .find(|w| w.id == id)
            .ok_or_else(|| Error::WorkspaceNotFound(id.to_string()))
    }

    /// F1 — register a new workspace, scaffolding its folder (agent contract,
    /// dirs, .gitignore), opening its store and making the first commit.
    pub fn add(
        &mut self,
        id: &str,
        display_name: &str,
        repo_path: impl AsRef<Path>,
        agent_ref: Option<&str>,
        git_remote: Option<String>,
    ) -> Result<Workspace> {
        if id.is_empty() {
            return Err(Error::Invalid("workspace id is empty".into()));
        }
        if self.file.workspaces.iter().any(|w| w.id == id) {
            return Err(Error::WorkspaceExists(id.to_string()));
        }
        // Resolve the agent: explicit choice (must exist) else the default.
        let agent_ref = match agent_ref {
            Some(a) if !a.is_empty() => {
                if !self.file.agents.iter().any(|ag| ag.id == a) {
                    return Err(Error::Invalid(format!("unknown agent '{a}'")));
                }
                Some(a.to_string())
            }
            _ => self.default_agent().map(|ag| ag.id.clone()),
        };
        let repo_path = repo_path.as_ref().to_path_buf();
        let ws = Workspace {
            id: id.to_string(),
            display_name: display_name.to_string(),
            repo_path: repo_path.to_string_lossy().to_string(),
            agent_ref,
            sensors: Vec::new(),
            mcp_servers: Vec::new(),
            approval_policy: ApprovalPolicy::default(),
            git_remote: git_remote.clone(),
        };

        scaffold_workspace(&repo_path, &ws)?;

        // Initialise the per-workspace store and export initial text state.
        let store = WorkspaceStore::open(&ws.id, &repo_path)?;
        store.set_config("workspace_id", &ws.id)?;
        store.export_text()?;

        // Build the (empty) memory recall index so a fresh workspace ships with
        // `.warren/index/` ready; it fills as memory is written / pulled.
        crate::memory::MemoryIndex::open(&repo_path)?.rebuild()?;

        // First commit (+ optional remote).
        crate::sync::git_init_if_needed(&repo_path)?;
        if let Some(remote) = &git_remote {
            crate::sync::set_remote(&repo_path, remote)?;
        }
        crate::sync::commit_all(&repo_path, "chore: scaffold warren workspace")?;

        self.file.workspaces.push(ws.clone());
        self.save()?;
        Ok(ws)
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        let before = self.file.workspaces.len();
        self.file.workspaces.retain(|w| w.id != id);
        if self.file.workspaces.len() == before {
            return Err(Error::WorkspaceNotFound(id.to_string()));
        }
        self.save()?;
        Ok(())
    }

    /// Bind a sensor to a workspace (F2). Scope decides exactly what it observes.
    /// Deprecated; prefer [`Registry::add_mcp_server`].
    pub fn add_sensor(&mut self, id: &str, binding: SensorBinding) -> Result<()> {
        let ws = self.get_mut(id)?;
        ws.sensors.push(binding);
        self.save()
    }

    // ---- update chip (desktop app) -------------------------------------

    /// The desktop app's update-chip state (dismissals + master mute).
    pub fn update_state(&self) -> &UpdateState {
        &self.file.update
    }

    /// Persist the version dismissed via the update chip's `×`. A release newer
    /// than `version` re-shows the chip (the UI compares semver).
    pub fn dismiss_update(&mut self, version: &str) -> Result<()> {
        self.file.update.dismissed_version = Some(version.to_string());
        self.save()
    }

    /// Open the durable store for a workspace.
    pub fn store(&self, id: &str) -> Result<WorkspaceStore> {
        let ws = self.get(id)?;
        WorkspaceStore::open(&ws.id, &ws.repo_path)
    }
}
