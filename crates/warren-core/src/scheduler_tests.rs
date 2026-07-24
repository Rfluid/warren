use super::*;

#[test]
fn every_5_minutes_is_due() {
    let spec = ScheduleSpec::new("*/5 * * * *");
    // Base time at an exact minute boundary (unix epoch is a Thursday 00:00 UTC).
    // next_run after 0 → should be the next matching minute.
    let n = next_run(&spec, 0);
    assert!(n > 0, "next run after epoch > 0");
    assert!(is_due(&spec, None, n), "due at next_run");
    assert!(!is_due(&spec, None, n - 1), "not yet due one second before");
}

#[test]
fn daily_at_9_30() {
    let spec = ScheduleSpec::new("30 9 * * *");
    let n = next_run(&spec, 0);
    assert!(n > 0);
    assert!(is_due(&spec, None, n));
    assert!(!is_due(&spec, Some(n), n + 3600), "already ran → not due");
}

#[test]
fn upcoming_is_strictly_increasing() {
    let spec = ScheduleSpec::new("30 9 * * *");
    let runs = upcoming(&spec, 0, 3);
    assert_eq!(runs.len(), 3);
    assert!(runs[0] < runs[1] && runs[1] < runs[2]);
    // 9:30 daily → consecutive runs are 24h apart.
    assert_eq!(runs[1] - runs[0], 86_400);
    assert_eq!(upcoming_labels(&spec, 0, 3).len(), 3);
}

#[test]
fn upcoming_empty_on_invalid_expr() {
    let spec = ScheduleSpec::new("not a cron");
    assert!(upcoming(&spec, 0, 3).is_empty());
    assert!(upcoming_labels(&spec, 0, 3).is_empty());
}
