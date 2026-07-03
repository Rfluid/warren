use std::path::{Path, PathBuf};

use warren_types::{McpServer, WrapPolicy};

use crate::error::{Error, Result};
use crate::mcp_file;

use super::Registry;

impl Registry {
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
}
