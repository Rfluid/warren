use super::*;

impl AppState {
    pub fn add_schedule(
        &mut self,
        name: String,
        workflow_id: Option<String>,
        cron: String,
        wake: bool,
    ) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if name.trim().is_empty() {
            return self.fail("schedule name is required");
        }
        let Some(workflow_id) = workflow_id else {
            return self.fail("pick a workflow for the schedule to run");
        };
        if cron.trim().is_empty() {
            return self.fail("cron expression is required (e.g. */5 * * * *)");
        }
        let spec = ScheduleSpec::new(cron.trim().to_string());
        let name = name.trim().to_string();
        let agent = self.schedule_agent.clone();
        self.act(move |eng| {
            let s = eng.add_schedule(&ws, &name, spec, &workflow_id, agent, wake)?;
            Ok(format!("Added schedule {} — {}", s.id, s.name))
        });
        self.schedule_form_open = false;
        self.schedule_agent = None;
    }

    /// Set (or clear, with `None`) a schedule's agent override after creation.
    pub fn set_schedule_agent(&mut self, id: String, agent: Option<String>) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_agent(&ws, &id, agent)?;
            Ok(format!("Schedule {} agent updated", s.id))
        });
    }

    pub fn remove_schedule(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            eng.remove_schedule(&ws, &id)?;
            Ok(format!("Removed schedule {id}"))
        });
    }

    pub fn set_schedule_enabled(&mut self, id: String, enabled: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_enabled(&ws, &id, enabled)?;
            let verb = if enabled { "Resumed" } else { "Paused" };
            Ok(format!("{verb} schedule {} — {}", s.id, s.name))
        });
    }

    /// Toggle a schedule's wake-from-suspend flag after creation. The flag is
    /// persisted here; the system RTC-wake unit is (re)built separately by
    /// `warren timer wake-sync` (sudo), so the status line reminds the user.
    pub fn set_schedule_wake(&mut self, id: String, wake: bool) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let s = eng.set_schedule_wake(&ws, &id, wake)?;
            Ok(if s.wake {
                format!(
                    "Schedule {} will wake the machine — run `warren timer wake-sync` (sudo) to arm the RTC alarm",
                    s.name
                )
            } else {
                format!(
                    "Schedule {} no longer wakes the machine — run `warren timer wake-sync` (sudo) to update",
                    s.name
                )
            })
        });
    }

    pub fn run_schedule(&mut self, id: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let (s, result) = eng.run_schedule(&ws, &id)?;
            if result.success {
                match &result.tmux_session {
                    Some(tmux) => Ok(format!(
                        "Launched schedule {} — {} (attach: tmux attach -t {tmux})",
                        s.id, s.name
                    )),
                    None => Ok(format!("Launched schedule {} — {}", s.id, s.name)),
                }
            } else {
                Ok(format!("Schedule {} failed to launch.", s.name))
            }
        });
    }

    pub fn tick(&mut self) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        self.act(move |eng| {
            let fired = eng.tick(&ws)?;
            if fired.is_empty() {
                Ok("No schedules due.".into())
            } else {
                let n = fired.len();
                let ok = fired.iter().filter(|(_, r)| r.success).count();
                Ok(format!("Ticked: {ok}/{n} schedule(s) ran successfully."))
            }
        });
    }

    // ---- sensors (F2) ---------------------------------------------------

    pub fn bind_sensor(&mut self, kind: SensorKind, scope_key: String) {
        let ws = match self.require_ws() {
            Ok(w) => w,
            Err(e) => return self.fail(e),
        };
        if scope_key.trim().is_empty() {
            return self.fail("sensor scope (channel/chat/JQL) is required");
        }
        let scope_key = scope_key.trim().to_string();
        self.act(move |eng| {
            let label = kind.as_str(); // &'static str — read before `kind` is moved
            eng.bind_sensor(
                &ws,
                kind,
                serde_json::json!({ "scope_key": scope_key.clone() }),
            )?;
            Ok(format!("Bound {label} sensor scoped to '{scope_key}'"))
        });
        self.sensor_form_open = false;
    }
}
