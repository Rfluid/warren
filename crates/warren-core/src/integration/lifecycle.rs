use std::path::Path;

use warren_types::Integration;

use crate::error::Result;

use super::compose_path;

// ---- lifecycle ----------------------------------------------------------

/// Bring an integration up: `docker compose up -d` for a bridge; a no-op for a
/// `direct` integration (warren launches its MCP per call, nothing to supervise).
pub fn up(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::up(&p),
        None => Ok(()),
    }
}

pub fn down(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::down(&p),
        None => Ok(()),
    }
}

pub fn restart(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::restart(&p),
        None => Ok(()),
    }
}

/// Suspend a bridge without tearing it down: `docker compose stop` halts the
/// container but keeps it (and its live session), so [`start`] can resume it
/// cheaply. The soft counterpart to [`down`] (which removes the container). A
/// no-op for a `direct` integration.
pub fn stop(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::stop(&p),
        None => Ok(()),
    }
}

/// Resume a `stop`ped bridge: `docker compose start`. The soft counterpart to
/// [`up`] — no recreate and no `.mcp.json` re-derive, since the container (and
/// its wiring) already exist. A no-op for a `direct` integration.
pub fn start(repo: &Path, i: &Integration) -> Result<()> {
    match compose_path(repo, i) {
        Some(p) => crate::docker::start(&p),
        None => Ok(()),
    }
}
