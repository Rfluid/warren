use std::path::Path;

use warren_types::{McpServer, WrapPolicy};

use crate::approval::{self, Proposal, Proposed};
use crate::error::{Error, Result};

use super::Engine;

impl Engine {
    // ---- approval queue (F4) -------------------------------------------

    /// Propose an actuator call through the gate. Outward sends land as pending
    /// drafts; internal Auto work fires immediately.
    pub fn propose(&self, ws: &str, p: Proposal) -> Result<Proposed> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        approval::propose(
            &store,
            Path::new(&workspace.repo_path),
            &workspace.approval_policy,
            &workspace.mcp_servers,
            p,
        )
    }

    pub fn list_approvals(
        &self,
        ws: &str,
        only_pending: bool,
    ) -> Result<Vec<warren_types::ApprovalRequest>> {
        self.store(ws)?.list_approvals(only_pending)
    }

    /// Paginated approval list (newest first). Returns `(page, total)`;
    /// `limit <= 0` means no limit.
    pub fn list_approvals_page(
        &self,
        ws: &str,
        only_pending: bool,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<warren_types::ApprovalRequest>, i64)> {
        let store = self.store(ws)?;
        Ok((
            store.list_approvals_page(only_pending, limit, offset)?,
            store.count_approvals(only_pending)?,
        ))
    }

    pub fn get_approval(&self, ws: &str, id: &str) -> Result<warren_types::ApprovalRequest> {
        self.store(ws)?
            .get_approval(id)?
            .ok_or_else(|| Error::Invalid(format!("approval not found: {id}")))
    }

    pub fn approve(&self, ws: &str, id: &str, edited_draft: Option<String>) -> Result<String> {
        let workspace = self.registry.get(ws)?.clone();
        let store = self.store(ws)?;
        approval::approve(
            &store,
            Path::new(&workspace.repo_path),
            &workspace.mcp_servers,
            id,
            edited_draft,
        )
    }

    /// Revise a still-pending request in place (draft / payload / reason). The
    /// request stays `Pending`, so the human gate is unchanged — this is not an
    /// approve. Returns the updated request.
    pub fn edit_approval(
        &self,
        ws: &str,
        id: &str,
        draft: Option<String>,
        payload: Option<serde_json::Value>,
        reason: Option<String>,
    ) -> Result<warren_types::ApprovalRequest> {
        let store = self.store(ws)?;
        approval::edit(&store, id, draft, payload, reason)
    }

    /// Reject a pending request. `feedback` (optional) is surfaced back to the
    /// agent so it can revise (F11).
    pub fn reject(&self, ws: &str, id: &str, feedback: Option<String>) -> Result<()> {
        let store = self.store(ws)?;
        approval::reject(&store, id, feedback)
    }

    // ---- wrapped MCP servers (the proxy gate) --------------------------

    pub fn add_mcp_server(&mut self, ws: &str, server: McpServer) -> Result<()> {
        self.registry.add_mcp_server(ws, server)
    }

    pub fn set_mcp_wrap(&mut self, ws: &str, server_id: &str, wrap: WrapPolicy) -> Result<()> {
        self.registry.set_mcp_wrap(ws, server_id, wrap)
    }

    pub fn remove_mcp_server(&mut self, ws: &str, server_id: &str) -> Result<()> {
        self.registry.remove_mcp_server(ws, server_id)
    }

    pub fn list_mcp_servers(&self, ws: &str) -> Result<Vec<McpServer>> {
        Ok(self.registry.get(ws)?.mcp_servers.clone())
    }

    pub fn mcp_server(&self, ws: &str, server_id: &str) -> Result<McpServer> {
        self.registry.mcp_server(ws, server_id)
    }
}
