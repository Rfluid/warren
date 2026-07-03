//! `warren timer` — the systemd user tick timer + system RTC-wake units.

use anyhow::Result;
use warren_core::Engine;
use warren_types::ScheduleSpec;

use crate::cli::TimerCmd;

/// The systemd user unit basenames warren installs.
const TIMER_UNIT: &str = "warren-tick.timer";
const SERVICE_UNIT: &str = "warren-tick.service";

/// `~/.config/systemd/user` — where user units live (honors `$XDG_CONFIG_HOME`).
fn systemd_user_dir() -> Result<std::path::PathBuf> {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
    Ok(base.join("systemd").join("user"))
}

/// Run `systemctl --user <args>`, surfacing a clear error if the user manager
/// isn't reachable (e.g. headless ssh without lingering).
fn systemctl(args: &[&str]) -> Result<()> {
    use std::process::Command as Proc;
    let status = Proc::new("systemctl")
        .arg("--user")
        .args(args)
        .status()
        .map_err(|e| anyhow::anyhow!("could not run systemctl (--user): {e}"))?;
    if !status.success() {
        anyhow::bail!("systemctl --user {} failed", args.join(" "));
    }
    Ok(())
}

/// The system RTC-wake unit basenames. These live in `/etc/systemd/system`
/// (not `--user`) because `WakeSystem=true` programs the hardware RTC alarm,
/// which only the system manager (root) can do.
const WAKE_TIMER_UNIT: &str = "warren-wake.timer";
const WAKE_SERVICE_UNIT: &str = "warren-wake.service";
const SYSTEM_UNIT_DIR: &str = "/etc/systemd/system";

/// Convert a standard 5-field cron expression to a systemd `OnCalendar=` value.
/// Handles the common cases: `M H * * *` → `*-*-* H:M:00 UTC`,
/// `*/N * * * *` → `*:0/N:00`. Falls back to minutely for unsupported patterns.
fn on_calendar(spec: &ScheduleSpec) -> String {
    let fields: Vec<&str> = spec.expr.split_whitespace().collect();
    if fields.len() != 5 {
        return "*-*-* *:*:00".into();
    }
    let (min, hour, _dom, _month, dow) = (fields[0], fields[1], fields[2], fields[3], fields[4]);

    // Every N minutes: "*/N * * * *"
    if let Some(n) = min.strip_prefix("*/") {
        if hour == "*" {
            return format!("*:0/{n}:00");
        }
    }

    // Exact minute + exact hour (daily or specific weekday): "M H * * [*|DOW]"
    if let (Ok(m), Ok(h)) = (min.parse::<u8>(), hour.parse::<u8>()) {
        let time = format!("{h:02}:{m:02}:00 UTC");
        if dow == "*" {
            return format!("*-*-* {time}");
        }
        let day_names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        if let Ok(d) = dow.parse::<usize>() {
            if d < 7 {
                return format!("{} *-*-* {}", day_names[d], time);
            }
        }
    }

    // Fallback: every minute (harmless over-wake, user has a complex expression)
    "*-*-* *:*:00".into()
}

/// Install / remove / inspect the systemd user timer that drives `warren tick`,
/// plus the system RTC-wake timer that wakes the box from suspend for
/// `wake`-flagged schedules. A single tick timer ticks *every* workspace, so
/// schedules added later are covered without re-running install. We bake the
/// installer's `PATH`/`SHELL` (and `WARREN_HOME` when overridden) into the
/// service so the detached `claude`/`tmux` the tick spawns resolve exactly as
/// they do in the user's terminal.
pub(crate) fn timer(eng: &Engine, home_override: Option<&str>, c: TimerCmd) -> Result<()> {
    use std::process::Command as Proc;
    match c {
        TimerCmd::Install { interval, linger } => {
            let dir = systemd_user_dir()?;
            std::fs::create_dir_all(&dir)?;

            let exe = std::env::current_exe()?;
            let exe = exe.to_string_lossy();
            let path = std::env::var("PATH").unwrap_or_default();
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());

            // Carry the home override forward: explicit --home wins, else an
            // ambient WARREN_HOME, else the service uses the default (~/.warren).
            let home = home_override
                .map(str::to_string)
                .or_else(|| std::env::var("WARREN_HOME").ok());
            let home_env = match &home {
                Some(h) => format!("Environment=WARREN_HOME={h}\n"),
                None => String::new(),
            };

            let service = format!(
                "[Unit]\n\
                 Description=Warren — fire due schedules across all workspaces\n\
                 \n\
                 [Service]\n\
                 Type=oneshot\n\
                 Environment=PATH={path}\n\
                 Environment=SHELL={shell}\n\
                 {home_env}\
                 ExecStart={exe} tick\n"
            );
            let timer = format!(
                "[Unit]\n\
                 Description=Warren scheduler tick (every {interval}s)\n\
                 \n\
                 [Timer]\n\
                 OnBootSec=30s\n\
                 OnUnitActiveSec={interval}s\n\
                 Persistent=true\n\
                 \n\
                 [Install]\n\
                 WantedBy=timers.target\n"
            );

            std::fs::write(dir.join(SERVICE_UNIT), service)?;
            std::fs::write(dir.join(TIMER_UNIT), timer)?;

            systemctl(&["daemon-reload"])?;
            systemctl(&["enable", "--now", TIMER_UNIT])?;

            println!("installed {TIMER_UNIT} — ticking every {interval}s");
            println!("  units:  {}", dir.display());
            println!("  status: warren timer status");

            let user = std::env::var("USER").unwrap_or_default();
            if linger {
                // Self-linger needs no root (logind polkit allows your own user).
                let ok = Proc::new("loginctl")
                    .args(["enable-linger", &user])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if ok {
                    println!("  linger: enabled — ticks fire while logged out");
                } else {
                    println!("  linger: FAILED — run `loginctl enable-linger {user}` manually");
                }
            } else {
                println!(
                    "  note:   for ticks while logged out, run `warren timer install --linger` \
                     (or `loginctl enable-linger {user}`)"
                );
            }

            // Arm the RTC-wake timer if any schedule wants the box woken.
            wake_sync(eng)?;
            Ok(())
        }
        TimerCmd::Uninstall => {
            // Best-effort disable; ignore failure if it was never enabled.
            let _ = Proc::new("systemctl")
                .args(["--user", "disable", "--now", TIMER_UNIT])
                .status();
            let dir = systemd_user_dir()?;
            for unit in [TIMER_UNIT, SERVICE_UNIT] {
                let p = dir.join(unit);
                if p.exists() {
                    std::fs::remove_file(&p)?;
                }
            }
            systemctl(&["daemon-reload"])?;
            println!("removed {TIMER_UNIT} + {SERVICE_UNIT}");
            // Tear down the system wake units too (best-effort, needs sudo).
            remove_wake_units();
            Ok(())
        }
        TimerCmd::Status => {
            // Show the timer + the next scheduled fire; non-fatal if absent.
            let _ = Proc::new("systemctl")
                .args(["--user", "--no-pager", "status", TIMER_UNIT])
                .status();
            let _ = Proc::new("systemctl")
                .args(["--user", "--no-pager", "list-timers", TIMER_UNIT])
                .status();
            let _ = Proc::new("systemctl")
                .args(["--no-pager", "list-timers", WAKE_TIMER_UNIT])
                .status();
            Ok(())
        }
        TimerCmd::WakeSync => wake_sync(eng),
    }
}

/// (Re)build the system RTC-wake timer from every enabled `wake` schedule across
/// all workspaces. With no wake schedules, the units are removed. Programming
/// the RTC alarm needs root, so this shells out to `sudo`.
fn wake_sync(eng: &Engine) -> Result<()> {
    // Collect every enabled, wake-flagged schedule across all workspaces.
    let mut cals: Vec<(String, String)> = Vec::new();
    for ws in eng.list_workspaces() {
        for s in eng.list_schedules(&ws.id).unwrap_or_default() {
            if s.enabled && s.wake {
                cals.push((s.name.clone(), on_calendar(&s.spec)));
            }
        }
    }

    if cals.is_empty() {
        remove_wake_units();
        println!("no wake schedules — removed {WAKE_TIMER_UNIT} (if present)");
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    let exe = exe.to_string_lossy();
    let on_calendar_lines: String = cals
        .iter()
        .map(|(name, cal)| format!("OnCalendar={cal}\n# ^ {name}\n"))
        .collect();

    // The service just holds the machine awake long enough for the user tick
    // (<= its interval) to notice the now-due schedule and launch it. It does
    // NOT run `warren tick` itself — that runs as the user via the user timer,
    // with the right HOME and environment.
    let service = format!(
        "[Unit]\n\
         Description=Warren RTC-wake hold ({exe})\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         ExecStart=/usr/bin/systemd-inhibit --what=sleep --why=\"warren wake hold\" /bin/sleep 150\n"
    );
    let timer = format!(
        "[Unit]\n\
         Description=Warren RTC wake for scheduled runs\n\
         \n\
         [Timer]\n\
         {on_calendar_lines}\
         WakeSystem=true\n\
         Persistent=false\n\
         \n\
         [Install]\n\
         WantedBy=timers.target\n"
    );

    // Stage the units in a temp dir, then install + enable them as root in one
    // sudo call (so the user is prompted at most once).
    let tmp = std::env::temp_dir().join(format!("warren-wake-{}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let svc_tmp = tmp.join(WAKE_SERVICE_UNIT);
    let tmr_tmp = tmp.join(WAKE_TIMER_UNIT);
    std::fs::write(&svc_tmp, service)?;
    std::fs::write(&tmr_tmp, timer)?;

    let script = format!(
        "install -m 0644 '{svc}' '{dir}/{svc_name}' && \
         install -m 0644 '{tmr}' '{dir}/{tmr_name}' && \
         systemctl daemon-reload && \
         systemctl enable --now '{tmr_name}'",
        svc = svc_tmp.display(),
        tmr = tmr_tmp.display(),
        dir = SYSTEM_UNIT_DIR,
        svc_name = WAKE_SERVICE_UNIT,
        tmr_name = WAKE_TIMER_UNIT,
    );
    let status = std::process::Command::new("sudo")
        .args(["sh", "-c", &script])
        .status()
        .map_err(|e| {
            anyhow::anyhow!("could not run sudo (needed to write {SYSTEM_UNIT_DIR}): {e}")
        })?;
    let _ = std::fs::remove_dir_all(&tmp);
    if !status.success() {
        anyhow::bail!("failed to install {WAKE_TIMER_UNIT} (sudo step returned non-zero)");
    }

    println!("armed {WAKE_TIMER_UNIT} — {} wake schedule(s):", cals.len());
    for (name, cal) in &cals {
        println!("  {cal}  ({name})");
    }
    println!("  note: wakes from SUSPEND only — a full power-off needs BIOS RTC / Wake-on-LAN");
    Ok(())
}

/// Disable + delete the system RTC-wake units (best-effort, needs sudo).
/// No-op (no sudo prompt) when the units aren't installed — `/etc/systemd/system`
/// is world-readable, so we can check without elevation.
fn remove_wake_units() {
    let installed = std::path::Path::new(SYSTEM_UNIT_DIR)
        .join(WAKE_TIMER_UNIT)
        .exists()
        || std::path::Path::new(SYSTEM_UNIT_DIR)
            .join(WAKE_SERVICE_UNIT)
            .exists();
    if !installed {
        return;
    }
    let script = format!(
        "systemctl disable --now '{tmr}' 2>/dev/null; \
         rm -f '{dir}/{tmr}' '{dir}/{svc}'; \
         systemctl daemon-reload",
        tmr = WAKE_TIMER_UNIT,
        svc = WAKE_SERVICE_UNIT,
        dir = SYSTEM_UNIT_DIR,
    );
    let _ = std::process::Command::new("sudo")
        .args(["sh", "-c", &script])
        .status();
}
