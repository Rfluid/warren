//! Machine-local workspace registry + workspace folder scaffolding.
//!
//! The registry itself (which folders are workspaces, their credential refs and
//! remotes) is machine state, not workspace state, so it lives at
//! `$WARREN_HOME/registry.json` (default `~/.warren/`) and is NOT git-synced.
//! Per-workspace durable state lives inside each workspace folder (see [`crate::store`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use warren_types::{
    Agent, AgentKind, ApprovalPolicy, CustomLaunch, McpServer, SensorBinding, UpdateState,
    Workspace, WrapPolicy,
};

use crate::error::{Error, Result};
use crate::mcp_file;
use crate::store::WorkspaceStore;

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

    // ---- wrapped MCP servers (the proxy gate) --------------------------

    /// Register an upstream MCP server warren will front via the proxy. The
    /// workspace `.mcp.json` is regenerated so the agent reaches it only through
    /// `warren-mcp proxy <id>`. See `docs/engineering/mcp-proxy.md`.
    pub fn add_mcp_server(&mut self, ws_id: &str, server: McpServer) -> Result<()> {
        if server.id.trim().is_empty() {
            return Err(Error::Invalid("mcp server id is empty".into()));
        }
        if server.id == "warren" {
            return Err(Error::Invalid(
                "'warren' is reserved for the core server".into(),
            ));
        }
        let ws = self.get(ws_id)?;
        if ws.mcp_servers.iter().any(|s| s.id == server.id) {
            return Err(Error::Invalid(format!(
                "mcp server '{}' already registered",
                server.id
            )));
        }
        let repo = PathBuf::from(&ws.repo_path);
        mcp_file::upsert_server(&repo, ws_id, &server)?;
        self.reload_mcp(ws_id, &repo)
    }

    /// Replace a registered server's wrap policy (scope + which tools gate).
    pub fn set_mcp_wrap(&mut self, ws_id: &str, server_id: &str, wrap: WrapPolicy) -> Result<()> {
        let ws = self.get(ws_id)?;
        if !ws.mcp_servers.iter().any(|s| s.id == server_id) {
            return Err(Error::Invalid(format!("unknown mcp server '{server_id}'")));
        }
        let repo = PathBuf::from(&ws.repo_path);
        mcp_file::set_wrap(&repo, ws_id, server_id, &wrap)?;
        self.reload_mcp(ws_id, &repo)
    }

    /// Remove a registered server + its `.mcp.json` proxy entry.
    pub fn remove_mcp_server(&mut self, ws_id: &str, server_id: &str) -> Result<()> {
        let ws = self.get(ws_id)?;
        let repo = PathBuf::from(&ws.repo_path);
        if !mcp_file::remove_server(&repo, ws_id, server_id)? {
            return Err(Error::Invalid(format!("unknown mcp server '{server_id}'")));
        }
        self.reload_mcp(ws_id, &repo)
    }

    /// Re-read a workspace's `.mcp.json` `warrenServers` into its in-memory set.
    fn reload_mcp(&mut self, ws_id: &str, repo: &Path) -> Result<()> {
        let loaded = mcp_file::load_servers(repo, ws_id)?;
        self.get_mut(ws_id)?.mcp_servers = loaded;
        Ok(())
    }

    /// Resolve one registered MCP server's launch config.
    pub fn mcp_server(&self, ws_id: &str, server_id: &str) -> Result<McpServer> {
        self.get(ws_id)?
            .mcp_servers
            .iter()
            .find(|s| s.id == server_id)
            .cloned()
            .ok_or_else(|| Error::Invalid(format!("unknown mcp server '{server_id}'")))
    }

    /// Rewrite `<repo>/.mcp.json`'s managed `mcpServers` stubs from the current
    /// `warrenServers`, preserving unmanaged entries.
    pub fn regenerate_mcp_json(&self, ws_id: &str) -> Result<()> {
        let ws = self.get(ws_id)?;
        mcp_file::regenerate(Path::new(&ws.repo_path), ws_id)
    }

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
         Agent: `{}`. The agent's command carries its own login/config. Sensors are\n\
         bound per workspace; until bound, the agent observes nothing.\n\n\
         ## warren MCP tools\n\n\
         `.mcp.json` wires the `warren` MCP server (the `warren-mcp` binary) scoped\n\
         to THIS workspace. Through it you can read tasks/queue/schedules/sensors,\n\
         manage your tasks and schedules, and **propose** actuator calls.\n\n\
         You can NOT approve or reject — outward sends (`*.send`, `jira.comment`,\n\
         `email.send`) always wait for the human in the approval queue. Propose\n\
         them with a draft; the human edits and approves. Internal work\n\
         (`git.commit`, `task.*`, `memory.write`) auto-fires when proposed.\n",
        ws.display_name,
        ws.agent_ref.as_deref().unwrap_or("default")
    );
    write_if_absent(&repo_path.join("AGENTS.md"), &agents_md)?;
    write_if_absent(&repo_path.join("AGENT.md"), "See AGENTS.md.\n")?;
    write_if_absent(&repo_path.join("CLAUDE.md"), "See AGENTS.md.\n")?;

    // Wire the per-workspace warren MCP server. A fresh workspace has no proxied
    // upstreams yet; they are added later under the `.mcp.json` `warrenServers`
    // key (see `mcp_file`). Portable on purpose: only ids are baked in (the
    // machine-local `$WARREN_HOME` is resolved at runtime), so this file is safe
    // to commit and sync across machines.
    write_if_absent(
        &repo_path.join(".mcp.json"),
        &format!("{}\n", serde_json::to_string_pretty(&mcp_json(ws))?),
    )?;
    Ok(())
}

/// Build the initial `.mcp.json` for a freshly scaffolded workspace: just the
/// `warren` core server (plus a proxy stub for any pre-existing server, normally
/// none). Once servers are registered, `mcp_file` owns the file and keeps the
/// `mcpServers` stubs in sync with `warrenServers`. The agent reaches every comms
/// MCP only through warren (invariant 6).
fn mcp_json(ws: &Workspace) -> serde_json::Value {
    // Portable on purpose: only ids are baked in (no machine-local paths), so the
    // file is safe to commit/sync. `warren-mcp` finds the registry via
    // `Registry::default_home()`, which resolves the real home even without $HOME.
    let mut servers = serde_json::Map::new();
    servers.insert(
        "warren".to_string(),
        serde_json::json!({
            "command": "warren-mcp",
            "env": { "WARREN_WORKSPACE": ws.id }
        }),
    );
    for s in &ws.mcp_servers {
        servers.insert(
            s.id.clone(),
            serde_json::json!({
                "command": "warren-mcp",
                "args": ["proxy", s.id],
                "env": { "WARREN_WORKSPACE": ws.id }
            }),
        );
    }
    serde_json::json!({ "mcpServers": servers })
}

fn write_if_absent(path: &Path, contents: &str) -> Result<()> {
    if !path.exists() {
        std::fs::write(path, contents)?;
    }
    Ok(())
}
