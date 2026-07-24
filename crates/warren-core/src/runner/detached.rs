use std::path::Path;
use std::process::{Command, Stdio};

use warren_types::{Agent, Workspace};

use crate::error::{Error, Result};
use crate::sessions;
use crate::util::now;

use super::command::{build_line, login_wrap, mint_session, resolve_command};
use super::{write_audit, RunResult};

/// Interactive detached launch via `tmux` (PTY-backed, resumable).
pub(super) fn spawn_tmux(
    ws: &Workspace,
    agent: &Agent,
    session_name: &str,
    prompt: &str,
    extra_args: &[String],
) -> Result<RunResult> {
    let repo = Path::new(&ws.repo_path);
    let command = resolve_command(agent);
    let session_id = mint_session(agent);

    // Interactive launch: prompt is the positional arg (no `-p`) so a Claude run
    // is picker-visible. Session id/name/prompt ride in the environment (tmux
    // `-e` injects them into the new session) so no user text is shell-escaped.
    let inner = build_line(&command, agent, false, session_id.is_some(), extra_args);
    // Run through the login shell so the detached session inherits the user's
    // full environment (PATH for warren-mcp, hook tools, node, …).
    let line = login_wrap(&inner);

    let tmux_session = match &session_id {
        Some(sid) => sessions::session_name(&ws.id, sid),
        None => sessions::session_name(&ws.id, &now().to_string()),
    };

    let repo_str = repo.to_string_lossy().to_string();
    let mut cmd = Command::new(sessions::tmux_bin());
    cmd.arg("new-session")
        .arg("-d")
        .arg("-s")
        .arg(&tmux_session)
        .arg("-c")
        .arg(&repo_str)
        .arg("-e")
        .arg(format!("WARREN_PROMPT={prompt}"));
    if let Some(sid) = &session_id {
        cmd.arg("-e")
            .arg(format!("WARREN_SESSION_ID={sid}"))
            .arg("-e")
            .arg(format!("WARREN_SESSION_NAME={session_name}"));
    }
    cmd.arg(&line);

    let output = cmd.output().map_err(|e| {
        Error::Invalid(format!(
            "could not launch tmux session (is tmux installed?): {e}"
        ))
    })?;

    let success = output.status.success();
    let result = RunResult {
        success,
        stdout: String::new(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        session_id,
        tmux_session: success.then(|| tmux_session.clone()),
    };

    write_audit(
        repo,
        &command,
        &result,
        session_name,
        prompt,
        "interactive-detached",
    )?;
    Ok(result)
}

/// Headless detached launch: spawn the command in the background (no PTY/tmux),
/// appending its output to a run log under `.agent/audit/runs/`. The child is
/// reparented when warren exits, so the run continues. Used for headless Custom
/// agents.
pub(super) fn spawn_background(
    ws: &Workspace,
    agent: &Agent,
    session_name: &str,
    prompt: &str,
    extra_args: &[String],
) -> Result<RunResult> {
    let repo = Path::new(&ws.repo_path);
    let command = resolve_command(agent);

    let inner = build_line(&command, agent, true, false, extra_args);
    let line = login_wrap(&inner);

    let dir = repo.join(".agent").join("audit").join("runs");
    std::fs::create_dir_all(&dir)?;
    let log_path = dir.join(format!("{}-bg.log", now()));
    let log = std::fs::File::create(&log_path)?;
    let log_err = log.try_clone()?;

    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(&line)
        .current_dir(repo)
        .env("WARREN_PROMPT", prompt)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err));

    let success = cmd.spawn().is_ok();
    let result = RunResult {
        success,
        stdout: String::new(),
        stderr: String::new(),
        session_id: None,
        tmux_session: None,
    };

    write_audit(
        repo,
        &command,
        &result,
        session_name,
        prompt,
        "headless-detached",
    )?;
    Ok(result)
}
