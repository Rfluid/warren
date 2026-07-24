use uuid::Uuid;
use warren_types::{Agent, PromptDelivery};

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
pub(super) fn login_wrap(inner: &str) -> String {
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
pub(super) fn build_line(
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
pub(super) fn mint_session(agent: &Agent) -> Option<String> {
    agent
        .kind
        .mints_session()
        .then(|| Uuid::new_v4().to_string())
}

/// The launch command for `agent`, honoring the `WARREN_AGENT_CMD` test override.
pub(super) fn resolve_command(agent: &Agent) -> String {
    std::env::var("WARREN_AGENT_CMD").unwrap_or_else(|_| agent.command.clone())
}
