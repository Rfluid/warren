//! Agent runner — spawns the workspace's agent for a task/schedule.
//!
//! The agent's `command` is a full shell command (resolved from the registry),
//! so it carries its own login/config — e.g. `CLAUDE_CONFIG_DIR=… claude`. We
//! run it with the workspace folder as cwd (so the agent picks up its `.agent/`
//! contract). The prompt is passed through the `WARREN_PROMPT` env var so it
//! needs no shell escaping. `WARREN_AGENT_CMD` overrides the command entirely
//! (escape hatch for testing).
//!
//! ## Launch modes
//!
//! - [`run_agent`] — **headless** (`-p`/`exec`). Runs to completion, captures
//!   stdout/stderr, returns success. Used for ad-hoc `warren run`. Headless
//!   Claude sessions are *not* shown in `claude --resume` (Claude excludes `-p`
//!   runs from the picker), though they're resumable by exact id.
//! - [`spawn_detached`] — fire-and-forget, used by workflows + schedules. The
//!   shape depends on the agent ([`warren_types::Agent::is_interactive`]):
//!   - **interactive** agents (Claude Code, Codex, an interactive Custom) launch
//!     in a `tmux` session with the prompt as the positional argument (no `-p`),
//!     so Claude records a normal interactive session that *does* appear in
//!     `claude --resume`. tmux supplies the PTY the TUI needs and keeps the
//!     session alive after `warren tick` exits. Manage the live processes with
//!     [`crate::sessions`] (list / kill / kill-idle / kill-all).
//!   - **headless** Custom agents spawn detached in the background (no PTY, no
//!     tmux); their output is appended to a run log under `.agent/audit/runs/`.
//!
//! ## Session identity (Claude Code only)
//!
//! For Claude Code agents we mint a known session id and pass it as
//! `--session-id <uuid>` (plus a human-readable `--name` for the `/resume`
//! picker). Because warren generates the id *before* the run, it can record it
//! and stamp the tasks/approvals the run produces — closing the "which session
//! made this approval?" gap. The id also rides in `WARREN_SESSION_ID`, which the
//! agent-spawned `warren-mcp` inherits, so that surface can attribute the work it
//! creates back to this session. The human resumes it with `claude -r <uuid>`
//! from the workspace folder (sessions are bucketed by cwd). These flags are
//! Claude-specific, so other [`AgentKind`]s run unchanged.

use std::path::Path;
use std::process::Command;

use warren_types::{Agent, Workspace};

use crate::error::{Error, Result};
use crate::util::now;

mod command;
mod detached;

#[cfg(test)]
mod tests;

use command::{build_line, mint_session, resolve_command};
use detached::{spawn_background, spawn_tmux};

/// Result of an agent run.
#[derive(Debug)]
pub struct RunResult {
    /// For headless runs ([`run_agent`]) this is the agent's exit success. For
    /// detached runs ([`spawn_detached`]) it means the session *launched* — the
    /// agent then runs asynchronously.
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    /// The Claude Code session id warren minted for this run (`--session-id`), so
    /// the human can `claude -r <id>` in the workspace. `None` for non–Claude
    /// Code agents (the flag is Claude-specific).
    pub session_id: Option<String>,
    /// For detached interactive runs, the `tmux` session hosting the live agent
    /// (`tmux attach -t <name>`). `None` for headless runs.
    pub tmux_session: Option<String>,
}

/// Append a run entry to the workspace audit trail (F9). Filenames include the
/// session id so several schedules firing in the same second don't collide.
fn write_audit(
    repo: &Path,
    command: &str,
    result: &RunResult,
    session_name: &str,
    prompt: &str,
    mode: &str,
) -> Result<()> {
    let dir = repo.join(".agent").join("audit").join("runs");
    std::fs::create_dir_all(&dir)?;
    let log = serde_json::json!({
        "ts": now(),
        "mode": mode,
        "command": command,
        "session_id": result.session_id,
        "session_name": session_name,
        "tmux_session": result.tmux_session,
        "prompt": prompt,
        "success": result.success,
        "stdout": result.stdout,
        "stderr": result.stderr,
    });
    let suffix = result
        .session_id
        .as_deref()
        .map(|s| &s[..s.len().min(8)])
        .unwrap_or("run");
    let path = dir.join(format!("{}-{}.json", now(), suffix));
    std::fs::write(path, serde_json::to_string_pretty(&log)?)?;
    Ok(())
}

/// Run `agent` **headless** with `prompt`, capturing its output. `extra_args`
/// are caller-supplied CLI flags (e.g. a workflow's
/// `--dangerously-skip-permissions`) inserted right after the command and before
/// warren's own flags. `session_name` labels the session for the run audit.
pub fn run_agent(
    ws: &Workspace,
    agent: &Agent,
    session_name: &str,
    prompt: &str,
    extra_args: &[String],
) -> Result<RunResult> {
    let repo = Path::new(&ws.repo_path);
    let command = resolve_command(agent);

    // Mint a session id for Claude Code so the run is addressable/resumable. The
    // id + name ride in the env so no user text is ever shell-escaped.
    let session_id = mint_session(agent);
    let line = build_line(&command, agent, true, session_id.is_some(), extra_args);

    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(&line)
        .current_dir(repo)
        .env("WARREN_PROMPT", prompt);
    if let Some(sid) = &session_id {
        cmd.env("WARREN_SESSION_ID", sid)
            .env("WARREN_SESSION_NAME", session_name);
    }

    let output = cmd
        .output()
        .map_err(|e| Error::Invalid(format!("could not launch agent (`{line}`): {e}")))?;

    let result = RunResult {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        session_id,
        tmux_session: None,
    };

    write_audit(repo, &command, &result, session_name, prompt, "headless")?;
    Ok(result)
}

/// Launch `agent` **detached** ("fire and forget"), returning immediately. The
/// shape depends on the agent: interactive agents run in a `tmux` session (PTY,
/// resumable, picker-visible); headless Custom agents spawn in the background
/// with output appended to a run log. Used by workflows + schedules.
pub fn spawn_detached(
    ws: &Workspace,
    agent: &Agent,
    session_name: &str,
    prompt: &str,
    extra_args: &[String],
) -> Result<RunResult> {
    if agent.is_interactive() {
        spawn_tmux(ws, agent, session_name, prompt, extra_args)
    } else {
        spawn_background(ws, agent, session_name, prompt, extra_args)
    }
}
