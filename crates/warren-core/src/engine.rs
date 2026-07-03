//! `Engine` — the orchestration façade and the API boundary every surface
//! (CLI now, GPUI UI and any cloud worker later) talks to.
//!
//! V1 is in-process (Q5): the CLI links the engine directly. The boundary is
//! kept *narrow and serializable* — every method takes/returns plain domain
//! types — so it can later sit behind a loopback socket without callers changing.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::registry::Registry;
use crate::store::WorkspaceStore;

mod approvals;
mod maintenance;
mod runs;
mod sync;
mod tasks;
mod workflows;
mod workspaces;

#[cfg(test)]
mod tests;

pub struct Engine {
    registry: Registry,
}

impl Engine {
    /// Open the engine against the default warren home (`$WARREN_HOME` or `~/.warren`).
    pub fn open_default() -> Result<Self> {
        Self::open(Registry::default_home())
    }

    pub fn open(home: impl AsRef<Path>) -> Result<Self> {
        Ok(Engine {
            registry: Registry::open(home)?,
        })
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    // ---- update chip (desktop app) -------------------------------------

    /// The version last dismissed via the desktop update chip, if any.
    pub fn update_dismissed_version(&self) -> Option<String> {
        self.registry.update_state().dismissed_version.clone()
    }

    /// Whether the user muted the update chip entirely (skips the network check).
    pub fn update_dismiss_all(&self) -> bool {
        self.registry.update_state().dismiss_all
    }

    /// Persist a per-version dismissal of the update chip.
    pub fn dismiss_update(&mut self, version: &str) -> Result<()> {
        self.registry.dismiss_update(version)
    }

    fn store(&self, id: &str) -> Result<WorkspaceStore> {
        self.registry.store(id)
    }

    /// Validate an optional agent override against the registry. An empty string
    /// is treated as "clear" (`None`); an unknown id is an error.
    fn check_agent_ref(&self, agent_ref: Option<String>) -> Result<Option<String>> {
        match agent_ref {
            Some(id) if !id.trim().is_empty() => {
                let id = id.trim().to_string();
                self.registry.get_agent(&id)?;
                Ok(Some(id))
            }
            _ => Ok(None),
        }
    }

    fn repo(&self, ws: &str) -> Result<PathBuf> {
        Ok(PathBuf::from(&self.registry.get(ws)?.repo_path))
    }
}
