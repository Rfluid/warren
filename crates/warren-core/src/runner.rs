//! Agent runner — spawns the workspace's agent for a task/schedule.
//!
//! The agent's `command` is a full shell command (resolved from the registry),
//! so it carries its own login/config — e.g. `CLAUDE_CONFIG_DIR=… claude`. We
//! run it via `sh -c` with the workspace folder as cwd (so the agent picks up
//! its `.agent/` contract) and append the headless prompt flag. The prompt is
//! passed through the `WARREN_PROMPT` env var so it needs no shell escaping.
//! `WARREN_AGENT_CMD` overrides the command entirely (escape hatch for testing).

use std::path::Path;
use std::process::Command;

use warren_types::Workspace;

use crate::error::{Error, Result};
use crate::util::now;

/// Result of an agent run.
#[derive(Debug)]
pub struct RunResult {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Run the workspace agent headless with `prompt`. `command` is the agent's
/// launch command (a shell snippet); we invoke `<command> -p "$WARREN_PROMPT"`.
pub fn run_agent(ws: &Workspace, command: &str, prompt: &str) -> Result<RunResult> {
    let repo = Path::new(&ws.repo_path);
    let command = std::env::var("WARREN_AGENT_CMD").unwrap_or_else(|_| command.to_string());
    // Append the headless prompt flag; the prompt itself rides in the env so we
    // never have to shell-escape user content.
    let line = format!("{command} -p \"$WARREN_PROMPT\"");

    let output = Command::new("sh")
        .arg("-c")
        .arg(&line)
        .current_dir(repo)
        .env("WARREN_PROMPT", prompt)
        .output()
        .map_err(|e| Error::Invalid(format!("could not launch agent (`{line}`): {e}")))?;

    let result = RunResult {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    };

    // Log the run to the workspace audit trail (F9).
    let dir = repo.join(".agent").join("audit").join("runs");
    std::fs::create_dir_all(&dir)?;
    let log = serde_json::json!({
        "ts": now(),
        "command": command,
        "prompt": prompt,
        "success": result.success,
        "stdout": result.stdout,
        "stderr": result.stderr,
    });
    let path = dir.join(format!("{}.json", now()));
    std::fs::write(path, serde_json::to_string_pretty(&log)?)?;

    Ok(result)
}
