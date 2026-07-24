use std::collections::BTreeMap;

use super::*;

#[test]
fn mcp_actuators_are_outward() {
    assert!(is_outward("mcp:whatsapp.send_message"));
    assert!(is_outward("mcp:discord.delete_message"));
}

#[test]
fn wrap_policy_classification() {
    let s = McpServer {
        id: "whatsapp".into(),
        command: "wa-mcp".into(),
        args: vec![],
        env: BTreeMap::new(),
        wrap: WrapPolicy {
            approval_tools: vec!["send_message".into()],
            read_tools: ReadTools::Rest,
            scope: serde_json::Value::Null,
        },
        cwd: None,
    };
    assert!(s.is_gated("send_message"));
    assert!(!s.is_read("send_message"));
    assert!(s.is_read("list_messages"));
}

fn scoped_server(scope: serde_json::Value) -> McpServer {
    McpServer {
        id: "whatsapp".into(),
        command: "wa-mcp".into(),
        args: vec![],
        env: BTreeMap::new(),
        wrap: WrapPolicy {
            approval_tools: vec!["send_message".into()],
            read_tools: ReadTools::Rest,
            scope,
        },
        cwd: None,
    }
}

#[test]
fn scope_allows_in_scope_and_denies_out_of_scope() {
    let s = scoped_server(serde_json::json!({"chats": ["x@s", "y@s"]}));
    // Gated send to an allowed chat → ok.
    assert!(s
        .check_scope(true, &serde_json::json!({"chat": "x@s", "message": "hi"}))
        .is_ok());
    // Gated send to a chat outside the set → denied.
    assert!(s
        .check_scope(true, &serde_json::json!({"chat": "z@s", "message": "hi"}))
        .is_err());
    // Read referencing an out-of-scope chat → denied.
    assert!(s
        .check_scope(false, &serde_json::json!({"chat": "z@s"}))
        .is_err());
}

#[test]
fn scope_fail_closed_on_gated_without_target() {
    let s = scoped_server(serde_json::json!({"chats": ["x@s"]}));
    // Gated call with no chat arg at all → denied (must target an in-scope chat).
    assert!(s
        .check_scope(true, &serde_json::json!({"message": "hi"}))
        .is_err());
    // Read with no chat arg → allowed (discovery/pagination not broken).
    assert!(s.check_scope(false, &serde_json::json!({})).is_ok());
}

#[test]
fn scope_alias_and_array_targets() {
    let s = scoped_server(serde_json::json!({"chats": ["x@s", "y@s"]}));
    // `recipient` is an alias for the chats dimension.
    assert!(s
        .check_scope(true, &serde_json::json!({"recipient": "y@s", "text": "hi"}))
        .is_ok());
    // Multi-recipient array: one out of scope → denied.
    assert!(s
        .check_scope(true, &serde_json::json!({"to": ["x@s", "z@s"]}))
        .is_err());
}

#[test]
fn scope_absent_or_unenforceable_allows() {
    // No scope → always ok.
    let none = scoped_server(serde_json::Value::Null);
    assert!(none
        .check_scope(true, &serde_json::json!({"chat": "anything"}))
        .is_ok());
    assert!(!none.wrap.has_enforceable_scope());
    // Unknown dimension (jql) → advisory only, not enforced.
    let jql = scoped_server(serde_json::json!({"jql": "project = X"}));
    assert!(jql
        .check_scope(true, &serde_json::json!({"chat": "anything"}))
        .is_ok());
    assert!(!jql.wrap.has_enforceable_scope());
    assert!(jql.wrap.scope_declared());
}

#[test]
fn outward_classification() {
    assert!(is_outward("whatsapp.send"));
    assert!(is_outward("discord.send"));
    assert!(is_outward("email.send"));
    assert!(!is_outward("git.commit"));
    assert!(!is_outward("task.update"));
    assert!(!is_outward("memory.write"));
}
