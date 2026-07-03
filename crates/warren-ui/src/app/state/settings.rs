use super::*;

impl AppState {
    // ---- update chip (header) ------------------------------------------

    /// Whether the user muted the update chip entirely (skips the GitHub check).
    pub fn update_dismiss_all(&self) -> bool {
        self.engine.update_dismiss_all()
    }

    /// The release version last dismissed via the chip's `×`, if any.
    pub fn update_dismissed_version(&self) -> Option<String> {
        self.engine.update_dismissed_version()
    }

    /// Persist a per-version dismissal of the update chip.
    pub fn dismiss_update(&mut self, version: &str) {
        if let Err(e) = self.engine.dismiss_update(version) {
            self.fail(format!("could not save dismissal: {e}"));
        }
    }

    /// Open a URL in the user's default browser (used by the update chip).
    pub fn open_url(&mut self, url: &str) {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        match std::process::Command::new(opener).arg(url).spawn() {
            Ok(_) => self.note(format!("Opened {url}")),
            Err(e) => self.fail(format!("could not open browser (`{opener}`): {e}")),
        }
    }

    // ---- wrapped MCP servers (the proxy gate) --------------------------

    /// Register an upstream MCP server and (optionally) classify its gated tools.
    /// `approval_tools_csv` is a comma-separated tool list; empty = none yet.
    pub fn add_mcp_server(&mut self, id: String, command: String, approval_tools_csv: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        let id = id.trim().to_string();
        let command = command.trim().to_string();
        if id.is_empty() || command.is_empty() {
            return self.fail("mcp server needs an id and a command");
        }
        let approval_tools: Vec<String> = approval_tools_csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.act(move |eng| {
            eng.add_mcp_server(
                &ws,
                McpServer {
                    id: id.clone(),
                    command,
                    args: Vec::new(),
                    env: BTreeMap::new(),
                    wrap: WrapPolicy {
                        approval_tools,
                        read_tools: warren_types::ReadTools::Rest,
                        scope: serde_json::Value::Null,
                    },
                    cwd: None,
                },
            )?;
            Ok(format!(
                "Registered MCP server '{id}' (.mcp.json regenerated)"
            ))
        });
        if !self.status_is_error {
            self.mcp_form_open = false;
        }
    }

    pub fn remove_mcp_server(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_mcp_server(&ws, &id)?;
            Ok(format!("Removed MCP server '{id}'"))
        });
    }

    // ---- doctor (F12) ---------------------------------------------------

    /// Run the workspace doctor and stash the report for rendering.
    pub fn run_doctor(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        match self.engine.doctor(&ws) {
            Ok(report) => {
                let fails = report
                    .checks
                    .iter()
                    .filter(|c| matches!(c.status, warren_types::CheckStatus::Fail))
                    .count();
                self.doctor_report = Some(report);
                self.note(format!("Doctor: {fails} failing check(s)"));
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Apply a deterministic doctor fix, then re-run doctor.
    pub fn doctor_fix(&mut self, check_id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        match self.engine.doctor_fix(&ws, &check_id) {
            Ok(msg) => self.note(msg),
            Err(e) => self.fail(e.to_string()),
        }
        self.reload();
        self.run_doctor();
    }
}
