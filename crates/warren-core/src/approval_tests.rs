use super::*;
use warren_types::ApprovalRule;

fn policy(default: ApprovalDecision, rules: Vec<ApprovalRule>) -> ApprovalPolicy {
    ApprovalPolicy { rules, default }
}

#[test]
fn outward_never_auto_even_if_policy_says_auto() {
    // Even a deliberately-misconfigured Auto rule cannot relax outward send.
    let p = policy(
        ApprovalDecision::Auto,
        vec![ApprovalRule {
            actuator: "whatsapp.send".into(),
            decision: ApprovalDecision::Auto,
        }],
    );
    assert_eq!(
        decide(&p, "whatsapp.send", true),
        ApprovalDecision::RequireHuman
    );
    // default-only path too.
    assert_eq!(
        decide(&p, "discord.send", true),
        ApprovalDecision::RequireHuman
    );
}

#[test]
fn outward_forbid_is_preserved() {
    let p = policy(
        ApprovalDecision::Auto,
        vec![ApprovalRule {
            actuator: "whatsapp.send".into(),
            decision: ApprovalDecision::Forbid,
        }],
    );
    assert_eq!(decide(&p, "whatsapp.send", true), ApprovalDecision::Forbid);
}

#[test]
fn internal_auto_by_default() {
    let p = ApprovalPolicy::default();
    assert_eq!(decide(&p, "git.commit", true), ApprovalDecision::Auto);
}

#[test]
fn internal_checkpoint_upgrades_to_human() {
    let p = ApprovalPolicy::default();
    assert_eq!(
        decide(&p, "git.commit", false),
        ApprovalDecision::RequireHuman
    );
}

/// Queue a pending request (an internal call with the per-task checkpoint on)
/// without firing anything.
fn pending_request(store: &WorkspaceStore) -> ApprovalRequest {
    match propose(
        store,
        std::path::Path::new("."),
        &ApprovalPolicy::default(),
        &[],
        Proposal::new("git.commit", serde_json::json!({"message": "wip"}))
            .draft("hi")
            .task_auto(false),
    )
    .unwrap()
    {
        Proposed::Pending(r) => r,
        other => panic!("expected pending, got {other:?}"),
    }
}

#[test]
fn edit_revises_pending_in_place_and_keeps_pending() {
    let repo = tempfile::tempdir().unwrap();
    let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();
    let req = pending_request(&store);

    let edited = edit(
        &store,
        &req.id,
        Some("revised".into()),
        Some(serde_json::json!({"message": "done"})),
        Some("because".into()),
    )
    .unwrap();

    assert_eq!(edited.state, ApprovalState::Pending);
    assert_eq!(edited.draft.as_deref(), Some("revised"));
    assert_eq!(edited.payload["message"], "done");
    assert_eq!(edited.reason.as_deref(), Some("because"));

    // Persisted, and omitted fields are left untouched.
    let again = edit(&store, &req.id, None, None, None).unwrap();
    assert_eq!(again.draft.as_deref(), Some("revised"));
    assert_eq!(again.reason.as_deref(), Some("because"));
}

#[test]
fn edit_rejects_non_pending() {
    let repo = tempfile::tempdir().unwrap();
    let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();
    let req = pending_request(&store);
    reject(&store, &req.id, None).unwrap();

    let err = edit(&store, &req.id, Some("nope".into()), None, None).unwrap_err();
    assert!(matches!(err, Error::ApprovalNotPending(_, _)));
}

#[test]
fn edit_unknown_id_errors() {
    let repo = tempfile::tempdir().unwrap();
    let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();
    let err = edit(&store, "apr-missing", None, None, None).unwrap_err();
    assert!(matches!(err, Error::ApprovalNotFound(_)));
}
