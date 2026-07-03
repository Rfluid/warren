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
