//! Docker supervisor — the lifecycle primitives behind a `bridge` integration's
//! compose (e.g. the WhatsApp bridge). Core owns up/down/restart + status so it
//! can detect and relaunch a dead bridge. Driven by [`crate::integration`] (keyed
//! by integration id), never a raw compose path; `restart_compose` is exposed as
//! an internal actuator concept and these are the primitives behind it.

use std::path::Path;
use std::process::Command;

use crate::error::{Error, Result};

fn compose(file: &Path, args: &[&str]) -> Result<std::process::Output> {
    Command::new("docker")
        .arg("compose")
        .arg("-f")
        .arg(file)
        .args(args)
        .output()
        .map_err(|e| Error::Docker(format!("spawn docker compose: {e}")))
}

fn compose_ok(file: &Path, args: &[&str]) -> Result<String> {
    let out = compose(file, args)?;
    if !out.status.success() {
        return Err(Error::Docker(format!(
            "docker compose {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn up(file: &Path) -> Result<()> {
    compose_ok(file, &["up", "-d"])?;
    Ok(())
}

pub fn down(file: &Path) -> Result<()> {
    compose_ok(file, &["down"])?;
    Ok(())
}

pub fn restart(file: &Path) -> Result<()> {
    compose_ok(file, &["restart"])?;
    Ok(())
}

/// Suspend the compose's services without removing them (`docker compose stop`).
/// Unlike [`down`], the container — and its in-image session state — survives,
/// so [`start`] can resume it without the cold-start cost of a fresh [`up`].
pub fn stop(file: &Path) -> Result<()> {
    compose_ok(file, &["stop"])?;
    Ok(())
}

/// Resume the previously-[`stop`]ped service containers (`docker compose start`).
/// The soft counterpart to [`up`]: no recreate, just restart the existing ones.
pub fn start(file: &Path) -> Result<()> {
    compose_ok(file, &["start"])?;
    Ok(())
}

/// Health/status of the compose's services (JSON lines from `docker compose ps`).
pub fn status(file: &Path) -> Result<String> {
    compose_ok(file, &["ps", "--format", "json"])
}
