use super::*;
use std::collections::BTreeMap;
use tempfile::tempdir;
use warren_types::ReadTools;

fn server(id: &str) -> McpServer {
    McpServer {
        id: id.to_string(),
        command: "node".into(),
        args: vec!["integrations/x/shim.js".into()],
        env: BTreeMap::from([("BRIDGE_URL".into(), "http://localhost:8080".into())]),
        wrap: WrapPolicy {
            approval_tools: vec!["send_message".into()],
            read_tools: ReadTools::Rest,
            scope: json!({ "chats": ["a@s.whatsapp.net"] }),
        },
        cwd: None,
    }
}

#[test]
fn upsert_preserves_unmanaged_entries_and_unknown_keys() {
    let dir = tempdir().unwrap();
    // Seed a file with a hand-added HTTP MCP and an unknown top-level key.
    let seed = json!({
        "mcpServers": { "sentry": { "type": "http", "url": "https://x/mcp" } },
        "customTopLevel": { "keep": true }
    });
    std::fs::write(
        dir.path().join(".mcp.json"),
        serde_json::to_string_pretty(&seed).unwrap(),
    )
    .unwrap();

    upsert_server(dir.path(), "ws", &server("whatsapp")).unwrap();
    let raw = read_raw(dir.path()).unwrap();

    // Unmanaged entries + unknown keys survive.
    assert_eq!(raw["mcpServers"]["sentry"]["type"], json!("http"));
    assert_eq!(raw["customTopLevel"]["keep"], json!(true));
    // Managed stub + core entry were derived.
    assert_eq!(raw["mcpServers"]["warren"]["command"], json!("warren-mcp"));
    assert_eq!(raw["mcpServers"]["whatsapp"]["args"][0], json!("proxy"));
    // The real def lives under warrenServers, portable (no cwd, no id).
    assert_eq!(raw["warrenServers"]["whatsapp"]["command"], json!("node"));
    assert!(raw["warrenServers"]["whatsapp"].get("id").is_none());
    assert!(raw["warrenServers"]["whatsapp"].get("cwd").is_none());
}

#[test]
fn load_resolves_env_and_cwd() {
    let dir = tempdir().unwrap();
    let mut s = server("whatsapp");
    s.env.insert("TOKEN".into(), "${MCP_TEST_TOKEN}".into());
    std::env::set_var("MCP_TEST_TOKEN", "secret123");
    upsert_server(dir.path(), "ws", &s).unwrap();

    let loaded = load_servers(dir.path(), "ws").unwrap();
    assert_eq!(loaded.len(), 1);
    let got = &loaded[0];
    assert_eq!(got.id, "whatsapp");
    assert_eq!(
        got.cwd.as_deref(),
        Some(dir.path().to_string_lossy().as_ref())
    );
    assert_eq!(got.env["TOKEN"], "secret123");
    assert_eq!(got.env["BRIDGE_URL"], "http://localhost:8080");
}

#[test]
fn remove_drops_def_and_stub() {
    let dir = tempdir().unwrap();
    upsert_server(dir.path(), "ws", &server("whatsapp")).unwrap();
    assert!(remove_server(dir.path(), "ws", "whatsapp").unwrap());
    let raw = read_raw(dir.path()).unwrap();
    assert!(raw["warrenServers"].as_object().unwrap().is_empty());
    assert!(raw["mcpServers"].get("whatsapp").is_none());
    // Core entry remains.
    assert_eq!(raw["mcpServers"]["warren"]["command"], json!("warren-mcp"));
    assert!(!remove_server(dir.path(), "ws", "whatsapp").unwrap());
}
