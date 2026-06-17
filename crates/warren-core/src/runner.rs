//! Agent runner — spawns a Claude agent for a task/schedule inside a workspace,
//! with that workspace's isolated credential dir.
//!
//! Roadmap Q1/Q2: distinct Claude subscriptions per workspace need isolated
//! config dirs. We point the agent at `$WARREN_HOME/credentials/<name>` via
//! `CLAUDE_CONFIG_DIR`, and run with the workspace folder as cwd so the agent
//! picks up its `.agent/` contract. The actual agent binary is configurable
//! (`WARREN_AGENT_CMD`, default `claude`) and invoked headless (`-p`).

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

/// Run the workspace agent headless with `prompt`. The credential dir is created
/// if missing so the first run can complete an interactive login out of band.
pub fn run_agent(cred_dir: &Path, ws: &Workspace, prompt: &str) -> Result<RunResult> {
    std::fs::create_dir_all(cred_dir)?;
    let repo = Path::new(&ws.repo_path);
    let cmd_name = std::env::var("WARREN_AGENT_CMD").unwrap_or_else(|_| "claude".to_string());

    let output = Command::new(&cmd_name)
        .arg("-p")
        .arg(prompt)
        .current_dir(repo)
        .env("CLAUDE_CONFIG_DIR", cred_dir)
        .output()
        .map_err(|e| {
            Error::Invalid(format!(
                "could not launch agent '{cmd_name}' (set WARREN_AGENT_CMD): {e}"
            ))
        })?;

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
        "credential": ws.credential_ref.name,
        "prompt": prompt,
        "success": result.success,
        "stdout": result.stdout,
        "stderr": result.stderr,
    });
    let path = dir.join(format!("{}.json", now()));
    std::fs::write(path, serde_json::to_string_pretty(&log)?)?;

    Ok(result)
}
