//! Integrations — the contract layer over `integrations/<id>/integration.toml`.
//!
//! An integration is a bounded adapter over one external service (see
//! `docs/engineering/integrations.md`). The manifest is the **single source of
//! truth**: warren derives the `.mcp.json` `warrenServers` entry from it
//! ([`derive_servers`] / [`sync_mcp`]), supervises its bridge via [`crate::docker`],
//! and answers "is it working right now?" with a two-layer health probe
//! ([`health`]): container liveness + an application-readiness GET.

use std::path::{Path, PathBuf};

use warren_types::{Integration, IntegrationKind, McpServer};

use crate::error::{Error, Result};

mod health;
mod lifecycle;

#[cfg(test)]
mod tests;

pub use health::health;
pub use lifecycle::{down, restart, start, stop, up};

/// Directory under the workspace root that holds integration folders.
const DIR: &str = "integrations";
const MANIFEST: &str = "integration.toml";

/// Discover every integration in a workspace by globbing
/// `integrations/*/integration.toml`. Sorted by id. A manifest that fails to
/// parse is an error (a malformed contract should be loud, not silently skipped).
pub fn discover(repo: &Path) -> Result<Vec<Integration>> {
    let root = repo.join(DIR);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest = path.join(MANIFEST);
        if !manifest.exists() {
            continue;
        }
        out.push(parse(&manifest, repo)?);
    }
    out.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));
    Ok(out)
}

/// Load one integration by id. Errors if it has no manifest.
pub fn load(repo: &Path, id: &str) -> Result<Integration> {
    let manifest = repo.join(DIR).join(id).join(MANIFEST);
    if !manifest.exists() {
        return Err(Error::Invalid(format!("unknown integration '{id}'")));
    }
    parse(&manifest, repo)
}

/// Parse a manifest, validate it, and record its dir relative to the repo.
fn parse(manifest: &Path, repo: &Path) -> Result<Integration> {
    let text = std::fs::read_to_string(manifest)?;
    let mut integ: Integration = toml::from_str(&text)
        .map_err(|e| Error::Invalid(format!("{}: {e}", manifest.display())))?;
    // Store the relative dir with forward slashes so the recorded value is
    // identical across platforms (Windows would otherwise yield backslashes).
    // `Path::join` accepts forward slashes on Windows, so consumers are unaffected.
    let dir = manifest
        .parent()
        .and_then(|p| p.strip_prefix(repo).ok())
        .map(|p| p.to_string_lossy().replace('\\', "/"));
    integ.dir = dir;
    validate(&integ)?;
    Ok(integ)
}

/// Enforce the manifest's internal consistency (the doctor reports this too, but
/// loading should also fail closed on a contradictory contract).
fn validate(i: &Integration) -> Result<()> {
    let id = &i.meta.id;
    if id.is_empty() {
        return Err(Error::Invalid("integration id is empty".into()));
    }
    if i.shim.command.is_empty() {
        return Err(Error::Invalid(format!("'{id}': [shim] command is empty")));
    }
    match i.meta.kind {
        IntegrationKind::Bridge => {
            let Some(b) = &i.bridge else {
                return Err(Error::Invalid(format!(
                    "'{id}': kind=bridge requires a [bridge] table"
                )));
            };
            if !b.health_url.starts_with("http://127.0.0.1")
                && !b.health_url.starts_with("http://localhost")
            {
                return Err(Error::Invalid(format!(
                    "'{id}': bridge.health_url must bind localhost (got '{}')",
                    b.health_url
                )));
            }
        }
        IntegrationKind::Direct => {
            if i.bridge.is_some() {
                return Err(Error::Invalid(format!(
                    "'{id}': kind=direct must not declare a [bridge] table"
                )));
            }
        }
    }
    Ok(())
}

/// The compose file for a bridge, resolved against the repo (workspace root).
pub fn compose_path(repo: &Path, i: &Integration) -> Option<PathBuf> {
    let (dir, bridge) = (i.dir.as_ref()?, i.bridge.as_ref()?);
    Some(repo.join(dir).join(&bridge.compose))
}

// ---- derivation: manifest -> .mcp.json ----------------------------------

/// The wrapped [`McpServer`] this integration derives (its proxy + wrap policy).
pub fn derive_server(i: &Integration) -> McpServer {
    i.to_mcp_server()
}

/// Whether the on-disk `.mcp.json` `warrenServers.<id>` matches what the manifest
/// derives. Compares the portable launch + wrap surface (ignoring the resolved,
/// machine-local `cwd`). `None` for `current` means the entry is missing.
pub fn drifts(i: &Integration, current: Option<&McpServer>) -> bool {
    let want = derive_server(i);
    match current {
        None => true,
        Some(got) => {
            want.command != got.command
                || want.args != got.args
                || want.env != got.env
                || want.wrap.approval_tools != got.wrap.approval_tools
                || want.wrap.scope != got.wrap.scope
        }
    }
}

/// Regenerate the workspace `.mcp.json` `warrenServers` from every integration
/// manifest (the manifest wins). Returns the ids that were (re)written.
pub fn sync_mcp(repo: &Path, ws_id: &str) -> Result<Vec<String>> {
    let integrations = discover(repo)?;
    let mut ids = Vec::new();
    for i in &integrations {
        crate::mcp_file::upsert_server(repo, ws_id, &derive_server(i))?;
        ids.push(i.meta.id.clone());
    }
    Ok(ids)
}
