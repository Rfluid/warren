//! The approval queue — Warren's safety core.
//!
//! Every actuator call the brain wants becomes an [`ApprovalRequest`] routed
//! through [`decide`]. Trust is two-class:
//!   - **Outward** (`*.send`, …) → ALWAYS `RequireHuman`. This is enforced here
//!     *before* consulting policy, so no config can relax it to silent send.
//!   - **Internal** → policy decides (`Auto` default), unless the task asked for
//!     a checkpoint (`task_auto = false`).
//!
//! Auto-decided internal calls execute immediately; everything else waits in the
//! queue as `Pending` until a human approves (then it fires) or rejects.

use warren_types::{
    is_outward, ApprovalDecision, ApprovalPolicy, ApprovalRequest, ApprovalState, McpServer,
};

use crate::error::{Error, Result};
use crate::store::WorkspaceStore;
use crate::util::{new_id, now};

/// Decide how an actuator call should be handled. `task_auto` is the per-task
/// trust toggle (F10): `false` forces a human checkpoint on internal work.
///
/// Invariant: outward actuators can never resolve to `Auto`.
pub fn decide(policy: &ApprovalPolicy, actuator: &str, task_auto: bool) -> ApprovalDecision {
    // Look up the policy rule (or fall back to the policy default).
    let policy_decision = policy
        .rules
        .iter()
        .find(|r| r.actuator == actuator)
        .map(|r| r.decision)
        .unwrap_or(policy.default);

    if is_outward(actuator) {
        // Forbid stays forbid; anything else (Auto or RequireHuman) clamps to
        // RequireHuman. Outward send can never be silent.
        return match policy_decision {
            ApprovalDecision::Forbid => ApprovalDecision::Forbid,
            _ => ApprovalDecision::RequireHuman,
        };
    }

    // Internal work: a per-task checkpoint upgrades Auto to RequireHuman.
    match policy_decision {
        ApprovalDecision::Auto if !task_auto => ApprovalDecision::RequireHuman,
        other => other,
    }
}

/// Builder for a proposed actuator call.
pub struct Proposal {
    pub actuator: String,
    pub payload: serde_json::Value,
    pub draft: Option<String>,
    pub reason: Option<String>,
    pub source: Option<String>,
    /// Per-task trust toggle for this call (true = auto, the default).
    pub task_auto: bool,
}

impl Proposal {
    pub fn new(actuator: impl Into<String>, payload: serde_json::Value) -> Self {
        Proposal {
            actuator: actuator.into(),
            payload,
            draft: None,
            reason: None,
            source: None,
            task_auto: true,
        }
    }

    pub fn draft(mut self, d: impl Into<String>) -> Self {
        self.draft = Some(d.into());
        self
    }
    pub fn reason(mut self, r: impl Into<String>) -> Self {
        self.reason = Some(r.into());
        self
    }
    pub fn source(mut self, s: impl Into<String>) -> Self {
        self.source = Some(s.into());
        self
    }
    pub fn task_auto(mut self, a: bool) -> Self {
        self.task_auto = a;
        self
    }
}

/// Outcome of proposing an actuator call.
#[derive(Debug)]
pub enum Proposed {
    /// Auto-decided and fired immediately. Carries the actuator result summary.
    Executed {
        request: ApprovalRequest,
        result: String,
    },
    /// Queued, awaiting a human decision.
    Pending(ApprovalRequest),
    /// Policy forbids this actuator; nothing was queued or run.
    Forbidden(ApprovalRequest),
}

/// Propose an actuator call: classify, then auto-fire / queue / forbid.
/// `servers` are the workspace's wrapped MCP servers (for executing approved
/// `mcp:*` calls); empty for internal-only proposals.
pub fn propose(
    store: &WorkspaceStore,
    repo_path: &std::path::Path,
    policy: &ApprovalPolicy,
    servers: &[McpServer],
    p: Proposal,
) -> Result<Proposed> {
    let decision = decide(policy, &p.actuator, p.task_auto);
    let mut req = ApprovalRequest {
        id: new_id("apr"),
        workspace: store.workspace().clone(),
        actuator: p.actuator,
        payload: p.payload,
        state: ApprovalState::Pending,
        draft: p.draft,
        reason: p.reason,
        source: p.source,
        feedback: None,
        created_at: now(),
        decided_at: None,
    };

    match decision {
        ApprovalDecision::Forbid => {
            req.state = ApprovalState::Forbidden;
            req.decided_at = Some(now());
            store.upsert_approval(&req)?;
            Ok(Proposed::Forbidden(req))
        }
        ApprovalDecision::Auto => {
            // Internal work only ever reaches here (outward + mcp:* clamp above).
            let result = crate::actuators::execute(store, repo_path, servers, &req)?;
            req.state = ApprovalState::Executed;
            req.decided_at = Some(now());
            store.upsert_approval(&req)?;
            Ok(Proposed::Executed {
                request: req,
                result,
            })
        }
        ApprovalDecision::RequireHuman => {
            store.upsert_approval(&req)?;
            Ok(Proposed::Pending(req))
        }
    }
}

/// Human approves a pending request → fire the actuator (F4). The optional
/// `edited_draft` replaces the draft text the human reviewed (outward sends).
pub fn approve(
    store: &WorkspaceStore,
    repo_path: &std::path::Path,
    servers: &[McpServer],
    id: &str,
    edited_draft: Option<String>,
) -> Result<String> {
    let mut req = store
        .get_approval(id)?
        .ok_or_else(|| Error::ApprovalNotFound(id.to_string()))?;
    if req.state != ApprovalState::Pending {
        return Err(Error::ApprovalNotPending(
            id.to_string(),
            format!("{:?}", req.state),
        ));
    }
    if let Some(d) = edited_draft {
        req.draft = Some(d);
    }
    let result = crate::actuators::execute(store, repo_path, servers, &req)?;
    req.state = ApprovalState::Executed;
    req.decided_at = Some(now());
    store.upsert_approval(&req)?;
    Ok(result)
}

/// Revise a still-**Pending** request in place: replace any of `draft`,
/// `payload`, or `reason`; the rest are left untouched (`None` = leave as-is).
///
/// The actuator and state are deliberately *not* editable: changing the actuator
/// would change the trust classification ([`decide`]), and the request stays
/// `Pending` so it still needs a human decision. Editing therefore never bypasses
/// the gate — which is why the agent (MCP) is allowed to call it (invariant 2).
pub fn edit(
    store: &WorkspaceStore,
    id: &str,
    draft: Option<String>,
    payload: Option<serde_json::Value>,
    reason: Option<String>,
) -> Result<ApprovalRequest> {
    let mut req = store
        .get_approval(id)?
        .ok_or_else(|| Error::ApprovalNotFound(id.to_string()))?;
    if req.state != ApprovalState::Pending {
        return Err(Error::ApprovalNotPending(
            id.to_string(),
            format!("{:?}", req.state),
        ));
    }
    if let Some(d) = draft {
        req.draft = Some(d);
    }
    if let Some(p) = payload {
        req.payload = p;
    }
    if let Some(r) = reason {
        req.reason = Some(r);
    }
    store.upsert_approval(&req)?;
    Ok(req)
}

/// Human rejects a pending request → state becomes `Rejected` (kept as a record).
/// `feedback` (optional) is surfaced back to the agent so it can revise (F11).
pub fn reject(store: &WorkspaceStore, id: &str, feedback: Option<String>) -> Result<()> {
    let mut req = store
        .get_approval(id)?
        .ok_or_else(|| Error::ApprovalNotFound(id.to_string()))?;
    if req.state != ApprovalState::Pending {
        return Err(Error::ApprovalNotPending(
            id.to_string(),
            format!("{:?}", req.state),
        ));
    }
    req.state = ApprovalState::Rejected;
    req.feedback = feedback;
    req.decided_at = Some(now());
    store.upsert_approval(&req)?;
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
