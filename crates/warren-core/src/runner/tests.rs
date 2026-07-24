use super::command::login_wrap;
use super::*;
use tempfile::tempdir;
use warren_types::{AgentKind, ApprovalPolicy, CustomLaunch, PromptDelivery, Workspace};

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
