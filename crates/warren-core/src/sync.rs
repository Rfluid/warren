//! Git sync engine (F8). Git is the cross-device transport. We shell out to the
//! `git` CLI rather than linking libgit2 — fewer deps, and it matches the user's
//! own resolution workflow on conflict (D3).
//!
//! Durable state is committed **as text**: callers export the store to
//! `state/*.json` first (see [`crate::engine::Engine::commit`]), so the binary
//! `.db` never enters history.

use std::path::Path;
use std::process::Command;

use crate::error::{Error, Result};

fn git(repo: &Path, args: &[&str]) -> Result<std::process::Output> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| Error::Git(format!("spawn git: {e}")))?;
    Ok(out)
}

fn git_ok(repo: &Path, args: &[&str]) -> Result<String> {
    let out = git(repo, args)?;
    if !out.status.success() {
        return Err(Error::Git(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// `git init` (idempotent) and ensure there's an initial identity/branch.
pub fn git_init_if_needed(repo: &Path) -> Result<()> {
    if repo.join(".git").exists() {
        return Ok(());
    }
    git_ok(repo, &["init", "-q", "-b", "main"])?;
    Ok(())
}

pub fn set_remote(repo: &Path, url: &str) -> Result<()> {
    // Replace if it already exists.
    let _ = git(repo, &["remote", "remove", "origin"]);
    git_ok(repo, &["remote", "add", "origin", url])?;
    Ok(())
}

/// Stage everything and commit. Returns Ok(false) if there was nothing to commit.
pub fn commit_all(repo: &Path, message: &str) -> Result<bool> {
    git_ok(repo, &["add", "-A"])?;
    // `git diff --cached --quiet` exits non-zero when there are staged changes.
    let staged = git(repo, &["diff", "--cached", "--quiet"])?;
    if staged.status.success() {
        return Ok(false); // nothing staged
    }
    // Pass identity inline so a fresh machine without global git config still works.
    git_ok(
        repo,
        &[
            "-c",
            "user.name=warren",
            "-c",
            "user.email=warren@localhost",
            "commit",
            "-q",
            "-m",
            message,
        ],
    )?;
    Ok(true)
}

pub fn push(repo: &Path) -> Result<()> {
    if !has_remote(repo)? {
        return Err(Error::Git("no 'origin' remote configured".into()));
    }
    git_ok(repo, &["push", "-u", "origin", "HEAD"])?;
    Ok(())
}

/// Pull with rebase. On conflict, abort the rebase and surface the conflicting
/// paths (D3 — no silent last-write-wins). Returns Ok(()) on a clean pull.
pub fn pull(repo: &Path) -> Result<()> {
    if !has_remote(repo)? {
        return Err(Error::Git("no 'origin' remote configured".into()));
    }
    let out = git(repo, &["pull", "--rebase", "origin", "main"])?;
    if out.status.success() {
        return Ok(());
    }
    // Detect conflicts and surface paths, then abort so the tree is left clean.
    let conflicts = git(repo, &["diff", "--name-only", "--diff-filter=U"])
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let _ = git(repo, &["rebase", "--abort"]);
    if conflicts.is_empty() {
        Err(Error::Git(format!(
            "pull failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    } else {
        Err(Error::Git(format!(
            "pull halted on conflict — resolve these paths then re-sync:\n{conflicts}"
        )))
    }
}

pub fn has_remote(repo: &Path) -> Result<bool> {
    let out = git(repo, &["remote"])?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|l| l.trim() == "origin"))
}

/// Short status (porcelain) for surfacing in UI/CLI.
pub fn status(repo: &Path) -> Result<String> {
    git_ok(repo, &["status", "--short", "--branch"])
}
