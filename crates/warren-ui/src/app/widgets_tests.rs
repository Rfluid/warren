use super::*;
use warren_types::{ApprovalRequest, Brief, Schedule, ScheduleSpec, Task, Workflow};

fn task(id: &str, title: &str, state: TaskState) -> Task {
    Task {
        id: id.into(),
        workspace: "ws".into(),
        title: title.into(),
        detail: String::new(),
        state,
        source: "human".into(),
        auto: true,
        created_at: 1,
        updated_at: 1,
    }
}

#[test]
fn task_count_combines_status_and_search_filters() {
    let tasks = [
        task("one", "Release checklist", TaskState::Open),
        task("two", "Release notes", TaskState::Done),
        task("three", "Triage", TaskState::Open),
    ];

    let count = tasks
        .iter()
        .filter(|task| task_matches(task, &[TaskState::Open], "release"))
        .count();

    assert_eq!(count, 1);
}

#[test]
fn pane_predicates_search_the_same_fields_as_their_rows() {
    let approval = ApprovalRequest {
        id: "approval-1".into(),
        workspace: "ws".into(),
        actuator: "email.send".into(),
        payload: serde_json::json!({"recipient": "ops@example.com"}),
        state: ApprovalState::Pending,
        draft: Some("Ship it".into()),
        reason: Some("Release is ready".into()),
        source: Some("task:one".into()),
        feedback: None,
        created_at: 1,
        decided_at: None,
    };
    assert!(approval_matches(
        &approval,
        &[ApprovalState::Pending],
        "release"
    ));
    assert!(!approval_matches(
        &approval,
        &[ApprovalState::Rejected],
        "release"
    ));

    let brief = Brief {
        id: "brief-1".into(),
        workspace: "ws".into(),
        title: "Daily report".into(),
        body: "Everything is healthy".into(),
        source: "agent".into(),
        tags: vec!["operations".into()],
        read_at: None,
        created_at: 1,
    };
    assert!(brief_matches(
        &brief,
        &[FeedReadFilter::Unread],
        "operations"
    ));
    assert!(!brief_matches(
        &brief,
        &[FeedReadFilter::Read],
        "operations"
    ));

    let workflow = Workflow {
        id: "workflow-1".into(),
        workspace: "ws".into(),
        name: "Deploy".into(),
        command: "Run deployment".into(),
        args: vec!["--production".into()],
        agent_ref: None,
        created_at: 1,
        updated_at: 1,
    };
    assert!(workflow_matches(&workflow, "production"));

    let schedule = Schedule {
        id: "schedule-1".into(),
        workspace: "ws".into(),
        name: "Nightly".into(),
        spec: ScheduleSpec::new("0 0 * * *"),
        workflow_id: workflow.id.clone(),
        agent_ref: None,
        enabled: true,
        wake: false,
        last_run: None,
        created_at: 1,
    };
    assert!(schedule_matches(
        &schedule,
        "Deploy",
        "daily at midnight",
        "deploy"
    ));
    assert!(schedule_matches(
        &schedule,
        "Deploy",
        "daily at midnight",
        "midnight"
    ));
}
