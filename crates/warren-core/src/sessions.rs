//! Spawned-session management — list and kill the detached `tmux` sessions that
//! warren launches for **interactive** agent runs (schedules + ad-hoc).
//!
//! Each scheduled run is launched in a detached tmux session named
//! `warren-<workspace>-<session-uuid>` (see [`crate::runner::spawn_detached`]).
//! tmux gives the interactive Claude Code TUI a real PTY and lets the session
//! outlive the `warren tick` process, so it stays both resumable *and*
//! picker-visible (`claude --resume`).
//!
//! Killing a tmux session only stops the live process — the Claude Code
//! transcript is written incrementally to
//! `~/.claude/projects/.../<uuid>.jsonl`, so the conversation **persists** and
//! remains resumable with `claude -r <uuid>` afterwards.

use std::process::Command;

use crate::error::{Error, Result};

/// tmux session-name prefix for every warren-launched run.
pub const PREFIX: &str = "warren-";

/// A live tmux session launched by warren.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Full tmux session name (`warren-<workspace>-<uuid>`).
    pub name: String,
    /// Workspace id parsed from the name.
    pub workspace: String,
    /// Claude Code session id — the resume id: `claude -r <session_id>`.
    pub session_id: String,
    /// Epoch seconds the tmux session was created.
    pub created: i64,
    /// Epoch seconds of the session's last activity (pane output/input).
    pub activity: i64,
    /// Whether a client is currently attached (someone is watching it).
    pub attached: bool,
}

impl Session {
    /// Seconds since the last activity, given `now` (epoch seconds).
    pub fn idle_secs(&self, now: i64) -> i64 {
        (now - self.activity).max(0)
    }

    /// A session is "idle" when no client is attached and it has had no activity
    /// for at least `idle_secs` seconds — i.e. the agent has finished its task
    /// and is just sitting at the prompt.
    pub fn is_idle(&self, now: i64, idle_secs: i64) -> bool {
        !self.attached && self.idle_secs(now) >= idle_secs
    }
}

/// The tmux binary to drive. Overridable for tests via `WARREN_TMUX`.
pub fn tmux_bin() -> String {
    std::env::var("WARREN_TMUX").unwrap_or_else(|_| "tmux".to_string())
}

/// Map an arbitrary string into a legal tmux name component (tmux forbids `.`
/// and `:` in session names; keep it conservative).
fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Build the tmux session name for a run: `warren-<workspace>-<session_id>`.
pub fn session_name(workspace: &str, session_id: &str) -> String {
    format!("{PREFIX}{}-{}", sanitize(workspace), session_id)
}

/// Parse a tmux session name produced by [`session_name`] back into
/// `(workspace, session_id)`. Returns `None` for names that aren't warren's.
/// The session id is a 36-char UUID at the tail, separated by `-`, so workspace
/// ids that themselves contain `-` parse correctly.
fn parse_name(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix(PREFIX)?;
    if rest.len() < 37 {
        return None;
    }
    let (ws, dashed_id) = rest.split_at(rest.len() - 37);
    let id = dashed_id.strip_prefix('-')?;
    if id.len() != 36 {
        return None;
    }
    Some((ws.to_string(), id.to_string()))
}

/// Parse `tmux list-sessions` output (our `-F` format) into warren sessions.
/// Non-warren sessions (wrong name shape) are skipped.
fn parse_list(text: &str) -> Vec<Session> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let name = f.next()?.to_string();
            let created = f.next()?.trim().parse().ok()?;
            let activity = f.next()?.trim().parse().ok()?;
            let attached = f.next()?.trim() != "0";
            let (workspace, session_id) = parse_name(&name)?;
            Some(Session {
                name,
                workspace,
                session_id,
                created,
                activity,
                attached,
            })
        })
        .collect()
}

/// List warren-launched tmux sessions. Optionally filter to one `workspace`.
/// A missing tmux server (nothing ever launched) is not an error — it returns
/// an empty list.
pub fn list(workspace: Option<&str>) -> Result<Vec<Session>> {
    let out = Command::new(tmux_bin())
        .args([
            "list-sessions",
            "-F",
            "#{session_name}\t#{session_created}\t#{session_activity}\t#{session_attached}",
        ])
        .output()
        .map_err(|e| Error::Invalid(format!("could not run tmux (is it installed?): {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        // No running server → no sessions yet.
        if err.contains("no server running") || err.trim().is_empty() {
            return Ok(vec![]);
        }
        return Err(Error::Invalid(format!(
            "tmux list-sessions failed: {}",
            err.trim()
        )));
    }

    let mut sessions = parse_list(&String::from_utf8_lossy(&out.stdout));
    if let Some(ws) = workspace {
        let want = sanitize(ws);
        sessions.retain(|s| s.workspace == want);
    }
    Ok(sessions)
}

/// Kill a single tmux session by name. The Claude Code transcript persists, so
/// the conversation stays resumable with `claude -r <session_id>`.
pub fn kill(name: &str) -> Result<()> {
    let out = Command::new(tmux_bin())
        .args(["kill-session", "-t", name])
        .output()
        .map_err(|e| Error::Invalid(format!("could not run tmux: {e}")))?;
    if !out.status.success() {
        return Err(Error::Invalid(format!(
            "tmux kill-session {name} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_round_trips_through_parse() {
        let id = "2711633f-33ab-4d45-b70c-2a49a7027b16";
        let name = session_name("vendeai", id);
        assert_eq!(name, format!("warren-vendeai-{id}"));
        assert_eq!(
            parse_name(&name),
            Some(("vendeai".to_string(), id.to_string()))
        );
    }

    #[test]
    fn parse_handles_workspace_ids_with_dashes() {
        let id = "2711633f-33ab-4d45-b70c-2a49a7027b16";
        let name = session_name("my-work-space", id);
        assert_eq!(
            parse_name(&name),
            Some(("my-work-space".to_string(), id.to_string()))
        );
    }

    #[test]
    fn parse_rejects_foreign_sessions() {
        assert_eq!(parse_name("editor"), None);
        assert_eq!(parse_name("warren-"), None);
        assert_eq!(parse_name("warren-ws-not-a-uuid"), None);
    }

    #[test]
    fn parse_list_skips_non_warren_and_reads_fields() {
        let id = "2711633f-33ab-4d45-b70c-2a49a7027b16";
        let text = format!(
            "editor\t100\t200\t1\n\
             warren-vendeai-{id}\t1000\t1500\t0\n",
        );
        let list = parse_list(&text);
        assert_eq!(list.len(), 1);
        let s = &list[0];
        assert_eq!(s.session_id, id);
        assert_eq!(s.workspace, "vendeai");
        assert_eq!(s.created, 1000);
        assert_eq!(s.activity, 1500);
        assert!(!s.attached);
    }

    #[test]
    fn idle_only_when_unattached_and_quiet() {
        let s = Session {
            name: "warren-w-x".into(),
            workspace: "w".into(),
            session_id: "x".into(),
            created: 0,
            activity: 1000,
            attached: false,
        };
        // 1800s after last activity, unattached → idle past a 30-min threshold.
        assert!(s.is_idle(2800, 1800));
        // Same elapsed time but attached → never idle.
        let attached = Session {
            attached: true,
            ..s.clone()
        };
        assert!(!attached.is_idle(2800, 1800));
        // Not enough elapsed time → not idle.
        assert!(!s.is_idle(1500, 1800));
    }
}
