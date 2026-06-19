//! Agent runner — spawns the workspace's agent for a task/schedule.
//!
//! The agent's `command` is a full shell command (resolved from the registry),
//! so it carries its own login/config — e.g. `CLAUDE_CONFIG_DIR=… claude`. We
//! run it via `sh -c` with the workspace folder as cwd (so the agent picks up
//! its `.agent/` contract) and append the headless prompt flag. The prompt is
//! passed through the `WARREN_PROMPT` env var so it needs no shell escaping.
//! `WARREN_AGENT_CMD` overrides the command entirely (escape hatch for testing).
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

use uuid::Uuid;
use warren_types::{AgentKind, Workspace};

use crate::error::{Error, Result};
use crate::util::now;

/// Result of an agent run.
#[derive(Debug)]
pub struct RunResult {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    /// The Claude Code session id warren minted for this run (`--session-id`), so
    /// the human can `claude -r <id>` in the workspace. `None` for non–Claude
    /// Code agents (the flag is Claude-specific).
    pub session_id: Option<String>,
}

/// Run the workspace agent headless with `prompt`. `command` is the agent's
/// launch command (a shell snippet). For Claude Code we invoke
/// `<command> --session-id <uuid> --name <session_name> -p "$WARREN_PROMPT"`;
/// other kinds get the plain `<command> -p "$WARREN_PROMPT"`. `session_name`
/// labels the session in Claude's `/resume` picker (e.g. the schedule name).
pub fn run_agent(
    ws: &Workspace,
    command: &str,
    kind: AgentKind,
    session_name: &str,
    prompt: &str,
) -> Result<RunResult> {
    let repo = Path::new(&ws.repo_path);
    let command = std::env::var("WARREN_AGENT_CMD").unwrap_or_else(|_| command.to_string());

    // Mint a session id for Claude Code so the run is addressable/resumable. The
    // id + name ride in the env so no user text is ever shell-escaped.
    let session_id = match kind {
        AgentKind::ClaudeCode => Some(Uuid::new_v4().to_string()),
    };
    let line = if session_id.is_some() {
        format!(
            "{command} --session-id \"$WARREN_SESSION_ID\" \
             --name \"$WARREN_SESSION_NAME\" -p \"$WARREN_PROMPT\""
        )
    } else {
        format!("{command} -p \"$WARREN_PROMPT\"")
    };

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
    };

    // Log the run to the workspace audit trail (F9).
    let dir = repo.join(".agent").join("audit").join("runs");
    std::fs::create_dir_all(&dir)?;
    let log = serde_json::json!({
        "ts": now(),
        "command": command,
        "session_id": result.session_id,
        "session_name": session_name,
        "prompt": prompt,
        "success": result.success,
        "stdout": result.stdout,
        "stderr": result.stderr,
    });
    let path = dir.join(format!("{}.json", now()));
    std::fs::write(path, serde_json::to_string_pretty(&log)?)?;

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use warren_types::{ApprovalPolicy, Workspace};

    fn ws(repo: &Path) -> Workspace {
        Workspace {
            id: "work".into(),
            display_name: "Work".into(),
            repo_path: repo.to_str().unwrap().to_string(),
            agent_ref: None,
            sensors: vec![],
            mcp_servers: vec![],
            approval_policy: ApprovalPolicy::default(),
            git_remote: None,
        }
    }

    #[test]
    fn claude_code_mints_and_records_a_session_id() {
        let repo = tempdir().unwrap();
        // `true` ignores the appended flags and exits 0 — no live agent needed.
        let r =
            run_agent(&ws(repo.path()), "true", AgentKind::ClaudeCode, "nightly", "hi").unwrap();
        assert!(r.success);
        let sid = r.session_id.expect("Claude Code run should mint a session id");
        // Valid v4 UUID shape (36 chars, version nibble '4').
        assert_eq!(sid.len(), 36);
        assert_eq!(sid.as_bytes()[14], b'4');

        // The id + name are persisted in the run audit entry.
        let runs = repo.path().join(".agent/audit/runs");
        let entry = std::fs::read_dir(&runs).unwrap().next().unwrap().unwrap().path();
        let logged: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(entry).unwrap()).unwrap();
        assert_eq!(logged["session_id"].as_str(), Some(sid.as_str()));
        assert_eq!(logged["session_name"].as_str(), Some("nightly"));
    }
}
