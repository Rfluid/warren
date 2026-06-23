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
use std::process::{Command, Stdio};

use uuid::Uuid;
use warren_types::{Agent, PromptDelivery, Workspace};

use crate::error::{Error, Result};
use crate::sessions;
use crate::util::now;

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

/// Wrap a string in single quotes for safe use inside `sh -c`, escaping any
/// embedded single quotes.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Wrap an agent command line so it runs inside the user's **login shell**,
/// picking up their full interactive environment (PATH → `warren-mcp`, hook
/// tools like `rtk`, `node`, version managers, etc.). A detached schedule
/// otherwise inherits whatever bare environment launched warren (a desktop
/// session's `PATH` is typically just `/usr/bin:/bin`), so anything installed
/// under `~/.local/bin`, nvm/pyenv, etc. would be missing.
///
/// Uses `$SHELL -lic` (login + interactive, so rc files that set up `PATH` are
/// sourced) and `exec`s the agent so no wrapper shell lingers. Set
/// `WARREN_LOGIN_SHELL=0` to launch the command unchanged.
fn login_wrap(inner: &str) -> String {
    if std::env::var("WARREN_LOGIN_SHELL").as_deref() == Ok("0") {
        return inner.to_string();
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    // `inner` references env vars (`$WARREN_PROMPT`, …); single-quoting it defers
    // their expansion to the login shell, which has them in its environment.
    format!("exec {shell} -lic {}", sh_quote(inner))
}

/// Build the caller-supplied flag clause (shell-quoted, with a leading space)
/// that rides between the command and warren's own flags.
fn extra_clause(extra_args: &[String]) -> String {
    if extra_args.is_empty() {
        return String::new();
    }
    let joined = extra_args
        .iter()
        .map(|a| sh_quote(a))
        .collect::<Vec<_>>()
        .join(" ");
    format!(" {joined}")
}

/// Assemble the shell line that launches `command` for `agent`, delivering the
/// prompt per the agent's convention. The prompt + session id/name ride in env
/// vars (`$WARREN_PROMPT`, …) so no user text is ever shell-escaped here.
///
/// `headless` selects the headless convention (Claude's `-p`, Codex's `exec`)
/// over the interactive one (positional). `has_session` adds the Claude-specific
/// `--session-id`/`--name` flags.
fn build_line(
    command: &str,
    agent: &Agent,
    headless: bool,
    has_session: bool,
    extra_args: &[String],
) -> String {
    let extra = extra_clause(extra_args);
    let sub = if headless {
        agent
            .headless_subcommand()
            .map(|s| format!(" {s}"))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let session = if has_session {
        " --session-id \"$WARREN_SESSION_ID\" --name \"$WARREN_SESSION_NAME\"".to_string()
    } else {
        String::new()
    };
    let head = format!("{command}{extra}{sub}{session}");
    match agent.prompt_delivery(headless) {
        PromptDelivery::Positional => format!("{head} \"$WARREN_PROMPT\""),
        PromptDelivery::Flag(flag) => format!("{head} {flag} \"$WARREN_PROMPT\""),
        PromptDelivery::Stdin => format!("printf '%s' \"$WARREN_PROMPT\" | {head}"),
        PromptDelivery::EnvOnly => head,
    }
}

/// Mint a session id for this agent if its backend wants one (Claude Code).
fn mint_session(agent: &Agent) -> Option<String> {
    agent
        .kind
        .mints_session()
        .then(|| Uuid::new_v4().to_string())
}

/// The launch command for `agent`, honoring the `WARREN_AGENT_CMD` test override.
fn resolve_command(agent: &Agent) -> String {
    std::env::var("WARREN_AGENT_CMD").unwrap_or_else(|_| agent.command.clone())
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

/// Interactive detached launch via `tmux` (PTY-backed, resumable).
fn spawn_tmux(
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
fn spawn_background(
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use warren_types::{AgentKind, ApprovalPolicy, CustomLaunch, Workspace};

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

    fn agent(command: &str, kind: AgentKind) -> Agent {
        Agent {
            id: "a".into(),
            display_name: kind.label().into(),
            kind,
            command: command.into(),
            is_default: false,
            custom: None,
        }
    }

    #[test]
    fn claude_code_mints_and_records_a_session_id() {
        let repo = tempdir().unwrap();
        // `true` ignores the appended flags and exits 0 — no live agent needed.
        let r = run_agent(
            &ws(repo.path()),
            &agent("true", AgentKind::ClaudeCode),
            "nightly",
            "hi",
            &[],
        )
        .unwrap();
        assert!(r.success);
        let sid = r
            .session_id
            .expect("Claude Code run should mint a session id");
        // Valid v4 UUID shape (36 chars, version nibble '4').
        assert_eq!(sid.len(), 36);
        assert_eq!(sid.as_bytes()[14], b'4');

        // The id + name are persisted in the run audit entry.
        let runs = repo.path().join(".agent/audit/runs");
        let entry = std::fs::read_dir(&runs)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let logged: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(entry).unwrap()).unwrap();
        assert_eq!(logged["session_id"].as_str(), Some(sid.as_str()));
        assert_eq!(logged["session_name"].as_str(), Some("nightly"));
        assert_eq!(logged["mode"].as_str(), Some("headless"));
    }

    #[test]
    fn extra_args_land_before_warren_flags() {
        let repo = tempdir().unwrap();
        // `echo` prints whatever flags it's handed, so we can see arg injection.
        let r = run_agent(
            &ws(repo.path()),
            &agent("echo", AgentKind::ClaudeCode),
            "nightly",
            "hi",
            &["--dangerously-skip-permissions".to_string()],
        )
        .unwrap();
        assert!(r.success);
        let flag_at = r
            .stdout
            .find("--dangerously-skip-permissions")
            .expect("flag echoed");
        let session_at = r.stdout.find("--session-id").expect("session flag echoed");
        assert!(
            flag_at < session_at,
            "extra args must precede warren's flags"
        );
    }

    #[test]
    fn codex_uses_exec_subcommand_when_headless_and_no_session() {
        let repo = tempdir().unwrap();
        let r = run_agent(
            &ws(repo.path()),
            &agent("echo", AgentKind::Codex),
            "nightly",
            "hi",
            &[],
        )
        .unwrap();
        assert!(r.success);
        // `echo exec hi` — Codex's headless subcommand precedes the prompt and no
        // Claude session flag is added.
        assert!(r.stdout.trim_start().starts_with("exec"), "{}", r.stdout);
        assert!(!r.stdout.contains("--session-id"));
        assert!(r.session_id.is_none());
    }

    #[test]
    fn custom_env_only_appends_nothing() {
        let repo = tempdir().unwrap();
        let mut a = agent("echo done", AgentKind::Custom);
        a.custom = Some(CustomLaunch {
            interactive: true,
            prompt: PromptDelivery::EnvOnly,
        });
        let r = run_agent(&ws(repo.path()), &a, "nightly", "the-prompt", &[]).unwrap();
        assert!(r.success);
        // The prompt is not on the command line (env-only); only the command runs.
        assert_eq!(r.stdout.trim(), "done");
        assert!(!r.stdout.contains("the-prompt"));
    }

    #[test]
    fn login_wrap_uses_login_shell_and_can_opt_out() {
        std::env::set_var("SHELL", "/bin/zsh");
        std::env::remove_var("WARREN_LOGIN_SHELL");
        let wrapped = login_wrap("claude \"$WARREN_PROMPT\"");
        // Login + interactive shell, agent exec'd, inner single-quoted so the
        // env var expands in the login shell (not at wrap time).
        assert_eq!(wrapped, "exec /bin/zsh -lic 'claude \"$WARREN_PROMPT\"'");

        std::env::set_var("WARREN_LOGIN_SHELL", "0");
        assert_eq!(login_wrap("claude x"), "claude x");
        std::env::remove_var("WARREN_LOGIN_SHELL");
    }

    #[test]
    fn spawn_detached_launches_via_tmux_stub_and_records() {
        let repo = tempdir().unwrap();
        // Stub tmux with `true`: it accepts any args and exits 0, so we exercise
        // the launch + audit path without a real tmux server.
        std::env::set_var("WARREN_TMUX", "true");
        let r = spawn_detached(
            &ws(repo.path()),
            &agent("claude", AgentKind::ClaudeCode),
            "nightly",
            "do the thing",
            &[],
        )
        .unwrap();
        std::env::remove_var("WARREN_TMUX");

        assert!(r.success);
        let sid = r.session_id.expect("detached run mints a session id");
        let tmux = r.tmux_session.expect("a launched session names its tmux");
        assert_eq!(tmux, format!("warren-work-{sid}"));

        let runs = repo.path().join(".agent/audit/runs");
        let entry = std::fs::read_dir(&runs)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let logged: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(entry).unwrap()).unwrap();
        assert_eq!(logged["mode"].as_str(), Some("interactive-detached"));
        assert_eq!(logged["tmux_session"].as_str(), Some(tmux.as_str()));
    }

    #[test]
    fn headless_custom_spawns_in_background_and_records() {
        let repo = tempdir().unwrap();
        let mut a = agent("true", AgentKind::Custom);
        a.custom = Some(CustomLaunch {
            interactive: false,
            prompt: PromptDelivery::Positional,
        });
        let r = spawn_detached(&ws(repo.path()), &a, "nightly", "hi", &[]).unwrap();
        assert!(r.success);
        assert!(r.tmux_session.is_none());
        assert!(r.session_id.is_none());

        let runs = repo.path().join(".agent/audit/runs");
        let modes: Vec<String> = std::fs::read_dir(&runs)
            .unwrap()
            .filter_map(|e| {
                let p = e.ok()?.path();
                if p.extension()?.to_str()? != "json" {
                    return None;
                }
                let v: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
                Some(v["mode"].as_str()?.to_string())
            })
            .collect();
        assert!(modes.iter().any(|m| m == "headless-detached"));
    }
}
