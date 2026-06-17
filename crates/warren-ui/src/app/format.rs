//! Pure formatting helpers (no GPUI types) shared across the panes.
//!
//! Warren stores every timestamp as unix-epoch **seconds, UTC** (see
//! `warren-types`), so we format without a date library: relative ages for the
//! UI, a compact `HH:MM` for schedule specs.

use warren_types::{ApprovalRequest, Schedule, ScheduleSpec};

/// Current wall-clock as unix seconds (UTC). The UI's only clock read.
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Human age of a past timestamp: "just now", "3m ago", "2h ago", "5d ago".
pub fn ago(ts: i64) -> String {
    let d = now_secs() - ts;
    if d < 0 {
        return until(ts);
    }
    match d {
        0..=44 => "just now".into(),
        45..=5399 => format!("{}m ago", (d + 30) / 60),
        5400..=86_399 => format!("{}h ago", (d + 1800) / 3600),
        _ => format!("{}d ago", d / 86_400),
    }
}

/// Human distance to a future timestamp: "now", "in 4m", "in 3h", "in 2d".
pub fn until(ts: i64) -> String {
    let d = ts - now_secs();
    if d <= 0 {
        return "now".into();
    }
    match d {
        0..=59 => "in <1m".into(),
        60..=5399 => format!("in {}m", (d + 30) / 60),
        5400..=86_399 => format!("in {}h", (d + 1800) / 3600),
        _ => format!("in {}d", d / 86_400),
    }
}

/// Compact label for a schedule's cadence: "every 10m", "daily 07:00 UTC".
pub fn spec_label(spec: &ScheduleSpec) -> String {
    match *spec {
        ScheduleSpec::EveryMinutes { minutes } => format!("every {minutes}m"),
        ScheduleSpec::DailyAt { hour, minute } => format!("daily {hour:02}:{minute:02} UTC"),
    }
}

/// When a schedule next fires, as a relative label (or "disabled").
pub fn next_run_label(s: &Schedule) -> String {
    if !s.enabled {
        return "disabled".into();
    }
    let now = now_secs();
    until(s.spec.next_run(s.last_run, now))
}

/// One-line summary of an approval's payload, keyed off the actuator. Outward
/// sends carry their text in `draft` (shown separately), so here we surface the
/// recipient / commit message / title rather than dumping raw JSON.
pub fn payload_summary(req: &ApprovalRequest) -> String {
    let p = &req.payload;
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).map(str::to_string);

    if let Some(to) = s("to").or_else(|| s("channel")).or_else(|| s("chat")) {
        return format!("→ {to}");
    }
    if let Some(msg) = s("message").or_else(|| s("title")).or_else(|| s("body")) {
        return truncate(&msg, 120);
    }
    // Fallback: compact JSON, truncated.
    match p {
        serde_json::Value::Null => String::new(),
        other => truncate(&other.to_string(), 120),
    }
}

/// Truncate to `max` chars with an ellipsis, on a char boundary.
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
