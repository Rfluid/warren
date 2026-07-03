use crate::error::Result;

use super::Engine;

impl Engine {
    // ---- sync (F8) ------------------------------------------------------

    /// Export durable state to text and commit it (durable-as-text, D1=b).
    pub fn commit(&self, ws: &str, message: &str) -> Result<bool> {
        let store = self.store(ws)?;
        store.export_text()?;
        crate::sync::commit_all(&self.repo(ws)?, message)
    }

    pub fn push(&self, ws: &str) -> Result<()> {
        crate::sync::push(&self.repo(ws)?)
    }

    pub fn pull(&self, ws: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        crate::sync::pull(&repo)?;
        // Rebuild the working DB from the freshly-pulled text state.
        let mut store = self.store(ws)?;
        store.import_text()?;
        Ok(())
    }

    pub fn sync_status(&self, ws: &str) -> Result<String> {
        crate::sync::status(&self.repo(ws)?)
    }

    // ---- integrations (the contract layer over docker) ------------------

    /// Discover every integration declared in the workspace
    /// (`integrations/*/integration.toml`).
    pub fn list_integrations(&self, ws: &str) -> Result<Vec<warren_types::Integration>> {
        crate::integration::discover(&self.repo(ws)?)
    }

    /// Load one integration by id.
    pub fn get_integration(&self, ws: &str, id: &str) -> Result<warren_types::Integration> {
        crate::integration::load(&self.repo(ws)?, id)
    }

    /// Spawn an integration: `docker compose up -d` for a bridge; a no-op for a
    /// `direct` one. Also (re)derives its `.mcp.json` wiring so the proxy stays
    /// consistent with the manifest.
    pub fn integration_up(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::mcp_file::upsert_server(&repo, ws, &crate::integration::derive_server(&i))?;
        crate::integration::up(&repo, &i)
    }

    pub fn integration_down(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::down(&repo, &i)
    }

    pub fn integration_restart(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::restart(&repo, &i)
    }

    /// Suspend a bridge integration without removing its container
    /// (`docker compose stop`); the live session survives for a cheap resume.
    /// The soft counterpart to [`Self::integration_down`]. No-op for a direct one.
    pub fn integration_stop(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::stop(&repo, &i)
    }

    /// Resume a previously-stopped bridge integration (`docker compose start`).
    /// The soft counterpart to [`Self::integration_up`] (no recreate / re-wire).
    /// No-op for a direct one.
    pub fn integration_start(&self, ws: &str, id: &str) -> Result<()> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        crate::integration::start(&repo, &i)
    }

    /// Two-layer health (container liveness + readiness probe) for one integration.
    pub fn integration_health(
        &self,
        ws: &str,
        id: &str,
    ) -> Result<warren_types::IntegrationHealth> {
        let repo = self.repo(ws)?;
        let i = crate::integration::load(&repo, id)?;
        Ok(crate::integration::health(&repo, &i))
    }

    /// Health for every integration in the workspace.
    pub fn integration_health_all(&self, ws: &str) -> Result<Vec<warren_types::IntegrationHealth>> {
        let repo = self.repo(ws)?;
        Ok(crate::integration::discover(&repo)?
            .iter()
            .map(|i| crate::integration::health(&repo, i))
            .collect())
    }

    /// Regenerate `.mcp.json` `warrenServers` from every integration manifest
    /// (the manifest is the source of truth). Returns the synced ids.
    pub fn sync_integrations(&self, ws: &str) -> Result<Vec<String>> {
        crate::integration::sync_mcp(&self.repo(ws)?, ws)
    }
}
