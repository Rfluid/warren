use super::*;
use crate::approval::{Proposal, Proposed};
use tempfile::tempdir;
use warren_types::ApprovalState;

#[test]
fn end_to_end_outward_send_gates_then_fires() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());

    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();

    // Internal work auto-fires (creates a task via actuator).
    let proposed = engine
        .propose(
            "work",
            Proposal::new(
                "task.create",
                serde_json::json!({"title": "triage", "detail": "from msg"}),
            ),
        )
        .unwrap();
    assert!(matches!(proposed, Proposed::Executed { .. }));
    assert_eq!(engine.list_tasks("work").unwrap().len(), 1);

    // Outward send is forced to pending even though default policy is Auto.
    let proposed = engine
        .propose(
            "work",
            Proposal::new("whatsapp.send", serde_json::json!({"to": "boss"}))
                .draft("Hi boss, on it."),
        )
        .unwrap();
    let pending = match proposed {
        Proposed::Pending(r) => r,
        other => panic!("expected pending, got {other:?}"),
    };
    assert_eq!(pending.state, ApprovalState::Pending);
    assert_eq!(engine.list_approvals("work", true).unwrap().len(), 1);

    // Human edits + approves → it fires.
    let result = engine
        .approve("work", &pending.id, Some("Hi boss, handled.".into()))
        .unwrap();
    assert!(result.contains("sent via whatsapp.send"));
    assert!(engine.list_approvals("work", true).unwrap().is_empty());

    // The send was recorded to the git-tracked outbox.
    let outbox = std::fs::read_to_string(repo.path().join("state").join("outbox.jsonl")).unwrap();
    assert!(outbox.contains("Hi boss, handled."));

    // Commit serializes durable state to text.
    engine.commit("work", "test: snapshot").unwrap();
    assert!(repo.path().join("state").join("tasks.json").exists());
    assert!(repo.path().join("state").join("approvals.json").exists());
}

#[test]
fn feed_brief_roundtrips_read_and_delete() {
    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());

    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();

    // Post a brief — it lands unread, never touches the approval queue.
    let b = engine
        .create_brief(
            "work",
            "Sales dashboard recap",
            "Revenue up 4% WoW; 2 deals stalled.",
            "schedule:sch_x",
            vec!["sales".into(), "daily".into()],
        )
        .unwrap();
    assert!(b.read_at.is_none());
    assert_eq!(engine.list_briefs("work").unwrap().len(), 1);
    assert!(engine.list_approvals("work", false).unwrap().is_empty());

    // Unread filter sees it; marking read removes it from the unread page.
    let (unread, total) = engine.list_briefs_page("work", true, 50, 0).unwrap();
    assert_eq!((unread.len(), total), (1, 1));
    let read = engine.set_brief_read("work", &b.id, true).unwrap();
    assert!(read.read_at.is_some());
    assert_eq!(engine.list_briefs_page("work", true, 50, 0).unwrap().1, 0);

    // Commit serializes the feed to git-tracked text.
    engine.commit("work", "test: feed snapshot").unwrap();
    assert!(repo.path().join("state").join("feed.json").exists());

    // Delete removes it; a second delete errors (unknown id).
    engine.delete_brief("work", &b.id).unwrap();
    assert!(engine.list_briefs("work").unwrap().is_empty());
    assert!(engine.delete_brief("work", &b.id).is_err());
}

#[test]
fn mcp_server_registers_regenerates_mcp_json_and_gates() {
    use std::collections::BTreeMap;
    use warren_types::{McpServer, ReadTools, WrapPolicy};

    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());
    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();

    engine
        .add_mcp_server(
            "work",
            McpServer {
                id: "whatsapp".into(),
                command: "true".into(), // on PATH; never actually spawned here
                args: vec![],
                env: BTreeMap::new(),
                wrap: WrapPolicy {
                    approval_tools: vec!["send_message".into()],
                    read_tools: ReadTools::Rest,
                    scope: serde_json::Value::Null,
                },
                cwd: None,
            },
        )
        .unwrap();

    // `.mcp.json` now wires a `warren-mcp proxy whatsapp` entry.
    let mcp: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo.path().join(".mcp.json")).unwrap())
            .unwrap();
    assert_eq!(
        mcp.pointer("/mcpServers/whatsapp/args/0")
            .and_then(|v| v.as_str()),
        Some("proxy")
    );

    // A wrapped act tool ALWAYS gates — never auto-fires, even though the
    // default policy is Auto. (We don't approve it: that would spawn `true`.)
    let proposed = engine
        .propose(
            "work",
            Proposal::new(
                "mcp:whatsapp.send_message",
                serde_json::json!({"chat": "x", "message": "hi"}),
            )
            .draft("hi"),
        )
        .unwrap();
    assert!(matches!(proposed, Proposed::Pending(_)));

    // Removing the server drops its proxy entry again.
    engine.remove_mcp_server("work", "whatsapp").unwrap();
    let mcp: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo.path().join(".mcp.json")).unwrap())
            .unwrap();
    assert!(mcp.pointer("/mcpServers/whatsapp").is_none());
}

#[test]
fn schedule_wake_flag_persists_and_toggles() {
    use warren_types::ScheduleSpec;

    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());
    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();

    // Added with wake=true → persisted as true.
    let wf = engine
        .add_workflow("work", "nightly", "do the nightly thing", vec![], None)
        .unwrap();
    let s = engine
        .add_schedule(
            "work",
            "nightly",
            ScheduleSpec::new("0 3 * * *"),
            &wf.id,
            None,
            true,
        )
        .unwrap();
    assert!(s.wake);
    let listed = engine.list_schedules("work").unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].wake);

    // Toggle off, then on again — survives a store round-trip each time.
    let off = engine.set_schedule_wake("work", &s.id, false).unwrap();
    assert!(!off.wake);
    assert!(!engine.list_schedules("work").unwrap()[0].wake);
    let on = engine.set_schedule_wake("work", &s.id, true).unwrap();
    assert!(on.wake);

    // Survives a fresh engine open (read back from SQLite, not cache).
    let engine2 = Engine::open(home.path()).unwrap();
    assert!(engine2.list_schedules("work").unwrap()[0].wake);
}

#[test]
fn workflow_and_schedule_agent_overrides_persist_and_resolve() {
    use warren_types::{AgentKind, ScheduleSpec};

    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());
    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();
    // A second backend to override onto (the seeded "claude" is the default).
    engine
        .add_agent("codex", "Codex", AgentKind::Codex, "", None)
        .unwrap();

    // Workflow pins codex; schedule overrides back to claude.
    let wf = engine
        .add_workflow("work", "nightly", "do it", vec![], Some("codex".into()))
        .unwrap();
    assert_eq!(wf.agent_ref.as_deref(), Some("codex"));
    let s = engine
        .add_schedule(
            "work",
            "nightly",
            ScheduleSpec::new("*/30 * * * *"),
            &wf.id,
            Some("claude".into()),
            false,
        )
        .unwrap();
    assert_eq!(s.agent_ref.as_deref(), Some("claude"));

    // Unknown agent ids are rejected.
    assert!(engine
        .add_workflow("work", "bad", "x", vec![], Some("nope".into()))
        .is_err());

    // Resolution precedence: schedule override → workflow → workspace default.
    let ws = engine.get_workspace("work").unwrap().clone();
    let reg = engine.registry();
    assert_eq!(
        reg.resolve_run_agent(&ws, &[wf.agent_ref.as_deref()]).kind,
        AgentKind::Codex
    );
    assert_eq!(
        reg.resolve_run_agent(&ws, &[s.agent_ref.as_deref(), wf.agent_ref.as_deref()])
            .kind,
        AgentKind::ClaudeCode
    );

    // Clearing the workflow override falls back to the workspace's agent.
    let wf = engine
        .update_workflow("work", &wf.id, None, None, None, Some(None))
        .unwrap();
    assert_eq!(wf.agent_ref, None);

    // Survives a fresh engine open (read back from SQLite text/db).
    let engine2 = Engine::open(home.path()).unwrap();
    let listed = engine2.list_schedules("work").unwrap();
    assert_eq!(listed[0].agent_ref.as_deref(), Some("claude"));
}

#[test]
fn doctor_passes_on_scaffold_then_detects_and_fixes() {
    use warren_types::CheckStatus;

    let home = tempdir().unwrap();
    let repo = tempdir().unwrap();
    std::env::set_var("WARREN_HOME", home.path());
    let mut engine = Engine::open(home.path()).unwrap();
    engine
        .add_workspace("work", "Work", repo.path().to_str().unwrap(), None, None)
        .unwrap();

    // A freshly-scaffolded workspace is healthy.
    let report = engine.doctor("work").unwrap();
    assert!(
        !report.has_failures(),
        "fresh scaffold should pass: {report:?}"
    );

    // Break the entrypoints → doctor flags it, fix repairs it.
    std::fs::remove_file(repo.path().join("AGENTS.md")).unwrap();
    let report = engine.doctor("work").unwrap();
    let check = report
        .checks
        .iter()
        .find(|c| c.id == "contract.entrypoints")
        .unwrap();
    assert_ne!(check.status, CheckStatus::Ok);

    engine.doctor_fix("work", "contract.entrypoints").unwrap();
    assert!(repo.path().join("AGENTS.md").exists());
    let report = engine.doctor("work").unwrap();
    assert!(report
        .checks
        .iter()
        .find(|c| c.id == "contract.entrypoints")
        .map(|c| c.status == CheckStatus::Ok)
        .unwrap());
}
