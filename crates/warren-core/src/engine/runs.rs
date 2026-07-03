use crate::error::{Error, Result};
use crate::runner::{self, RunResult};
use crate::sessions;
use crate::util::now;

use super::Engine;

impl Engine {
    // ---- interactive agent (F6) ----------------------------------------

    /// Run the workspace agent once with an ad-hoc prompt.
    pub fn run(&self, ws: &str, prompt: &str) -> Result<RunResult> {
        let workspace = self.registry.get(ws)?.clone();
        let agent = self.registry.resolve_run_agent(&workspace, &[]);
        runner::run_agent(&workspace, &agent, "manual run", prompt, &[])
    }

    // ---- spawned sessions (tmux) ---------------------------------------

    /// List the live agent sessions (detached tmux) warren launched for a
    /// workspace. Each maps to a resumable Claude session (`claude -r <id>`).
    pub fn list_sessions(&self, ws: &str) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        sessions::list(Some(ws))
    }

    /// Kill one live session by its tmux name or its Claude session id. The
    /// Claude Code transcript persists, so it stays resumable afterwards.
    pub fn kill_session(&self, ws: &str, target: &str) -> Result<sessions::Session> {
        self.registry.get(ws)?;
        let found = sessions::list(Some(ws))?
            .into_iter()
            .find(|s| s.name == target || s.session_id == target)
            .ok_or_else(|| {
                Error::Invalid(format!("no live session `{target}` in workspace {ws}"))
            })?;
        sessions::kill(&found.name)?;
        Ok(found)
    }

    /// Kill sessions idle for at least `idle_secs` (no client attached and no
    /// recent activity). Returns the killed sessions; transcripts persist.
    pub fn kill_idle_sessions(&self, ws: &str, idle_secs: i64) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        let at = now();
        let mut killed = Vec::new();
        for s in sessions::list(Some(ws))? {
            if s.is_idle(at, idle_secs) {
                sessions::kill(&s.name)?;
                killed.push(s);
            }
        }
        Ok(killed)
    }

    /// Kill every live session in a workspace. Returns the killed sessions;
    /// transcripts persist (resumable with `claude -r <id>`).
    pub fn kill_all_sessions(&self, ws: &str) -> Result<Vec<sessions::Session>> {
        self.registry.get(ws)?;
        let mut killed = Vec::new();
        for s in sessions::list(Some(ws))? {
            sessions::kill(&s.name)?;
            killed.push(s);
        }
        Ok(killed)
    }
}
