//! Machine-local workspace registry + workspace folder scaffolding.
//!
//! The registry itself (which folders are workspaces, their credential refs and
//! remotes) is machine state, not workspace state, so it lives at
//! `$WARREN_HOME/registry.json` (default `~/.warren/`) and is NOT git-synced.
//! Per-workspace durable state lives inside each workspace folder (see [`crate::store`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use warren_types::{ApprovalPolicy, CredentialRef, SensorBinding, Workspace};

use crate::error::{Error, Result};
use crate::store::WorkspaceStore;

#[derive(Debug, Default, Serialize, Deserialize)]
struct RegistryFile {
    workspaces: Vec<Workspace>,
}

/// The machine-local registry of workspaces.
pub struct Registry {
    home: PathBuf,
    file: RegistryFile,
}

impl Registry {
    /// Resolve the warren home dir: `$WARREN_HOME`, else `~/.warren`.
    pub fn default_home() -> PathBuf {
        if let Ok(h) = std::env::var("WARREN_HOME") {
            return PathBuf::from(h);
        }
        let base = std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join(".warren")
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
        Ok(Registry { home, file })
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
        credential: &str,
        git_remote: Option<String>,
    ) -> Result<Workspace> {
        if id.is_empty() {
            return Err(Error::Invalid("workspace id is empty".into()));
        }
        if self.file.workspaces.iter().any(|w| w.id == id) {
            return Err(Error::WorkspaceExists(id.to_string()));
        }
        let repo_path = repo_path.as_ref().to_path_buf();
        let ws = Workspace {
            id: id.to_string(),
            display_name: display_name.to_string(),
            repo_path: repo_path.to_string_lossy().to_string(),
            credential_ref: CredentialRef {
                name: credential.to_string(),
            },
            sensors: Vec::new(),
            approval_policy: ApprovalPolicy::default(),
            git_remote: git_remote.clone(),
        };

        scaffold_workspace(&repo_path, &ws)?;

        // Initialise the per-workspace store and export initial text state.
        let store = WorkspaceStore::open(&ws.id, &repo_path)?;
        store.set_config("workspace_id", &ws.id)?;
        store.export_text()?;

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
    pub fn add_sensor(&mut self, id: &str, binding: SensorBinding) -> Result<()> {
        let ws = self.get_mut(id)?;
        ws.sensors.push(binding);
        self.save()
    }

    /// Resolve the isolated Claude config/credential dir for a workspace.
    /// Each subscription gets its own dir under `$WARREN_HOME/credentials/<name>`
    /// so distinct workspaces can run distinct subscriptions (vision constraint 3).
    pub fn credential_dir(&self, ws: &Workspace) -> PathBuf {
        self.home.join("credentials").join(&ws.credential_ref.name)
    }

    /// Open the durable store for a workspace.
    pub fn store(&self, id: &str) -> Result<WorkspaceStore> {
        let ws = self.get(id)?;
        WorkspaceStore::open(&ws.id, &ws.repo_path)
    }
}

/// Lay down the agent-agnostic workspace skeleton: `.agent/` dirs, the
/// `AGENT.md`/`AGENTS.md`/`CLAUDE.md` entrypoints, `state/`, and a `.gitignore`
/// that keeps the working `.db`, the recall index and credentials out of git.
fn scaffold_workspace(repo_path: &Path, ws: &Workspace) -> Result<()> {
    std::fs::create_dir_all(repo_path)?;
    for d in [
        ".agent/memory/facts",
        ".agent/memory/patterns",
        ".agent/memory/lessons",
        ".agent/audit",
        ".agent/context",
        "state",
        ".warren",
    ] {
        std::fs::create_dir_all(repo_path.join(d))?;
    }

    write_if_absent(
        &repo_path.join(".gitignore"),
        "# Warren working state — rebuilt from state/*.json on pull.\n\
         .warren/\n\
         # Memory recall index — the only ephemeral piece.\n\
         .warren/index/\n\
         # Secrets never enter git.\n\
         credentials/\n",
    )?;

    let agents_md = format!(
        "# {} — warren workspace\n\n\
         This folder is a warren workspace (isolation boundary). Warren provisions\n\
         and git-syncs it; \"talking to warren\" = running your agent inside it.\n\n\
         - Durable state: `state/*.json` (git-synced as text; SQLite rebuilt on pull).\n\
         - Audit trail: `.agent/audit/`.\n\
         - Memory: `.agent/memory/` (MD, diffable).\n\n\
         Credential: `{}`. Sensors are bound per workspace; until bound, the agent\n\
         observes nothing.\n",
        ws.display_name, ws.credential_ref.name
    );
    write_if_absent(&repo_path.join("AGENTS.md"), &agents_md)?;
    write_if_absent(&repo_path.join("AGENT.md"), "See AGENTS.md.\n")?;
    write_if_absent(&repo_path.join("CLAUDE.md"), "See AGENTS.md.\n")?;
    Ok(())
}

fn write_if_absent(path: &Path, contents: &str) -> Result<()> {
    if !path.exists() {
        std::fs::write(path, contents)?;
    }
    Ok(())
}
