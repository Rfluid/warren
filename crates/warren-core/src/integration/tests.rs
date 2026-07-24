use super::health::container_status;
use super::*;
use tempfile::tempdir;

fn write_manifest(repo: &Path, id: &str, body: &str) {
    let dir = repo.join(DIR).join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MANIFEST), body).unwrap();
}

const WHATSAPP: &str = r#"
[integration]
id = "whatsapp"
display_name = "WhatsApp"
kind = "bridge"

[bridge]
compose = "docker-compose.yml"
container = "vendeai-whatsapp-bridge"
health_url = "http://127.0.0.1:8080/health"

[shim]
command = "node"
args = ["integrations/whatsapp/shim/index.js"]
env = { BRIDGE_URL = "http://localhost:8080" }

[tools]
approval = ["send_message"]
scope_dims = ["chats"]
scope = { chats = ["a@s.whatsapp.net"] }
"#;

#[test]
fn discover_parses_and_sets_dir() {
    let dir = tempdir().unwrap();
    write_manifest(dir.path(), "whatsapp", WHATSAPP);
    let found = discover(dir.path()).unwrap();
    assert_eq!(found.len(), 1);
    let i = &found[0];
    assert_eq!(i.meta.id, "whatsapp");
    assert_eq!(i.meta.kind, IntegrationKind::Bridge);
    assert_eq!(i.dir.as_deref(), Some("integrations/whatsapp"));
    assert_eq!(
        compose_path(dir.path(), i).unwrap(),
        dir.path().join("integrations/whatsapp/docker-compose.yml")
    );
}

#[test]
fn derives_mcp_server_surface() {
    let dir = tempdir().unwrap();
    write_manifest(dir.path(), "whatsapp", WHATSAPP);
    let i = load(dir.path(), "whatsapp").unwrap();
    let s = derive_server(&i);
    assert_eq!(s.id, "whatsapp");
    assert_eq!(s.command, "node");
    assert_eq!(s.wrap.approval_tools, vec!["send_message".to_string()]);
    assert_eq!(s.wrap.scope["chats"][0], "a@s.whatsapp.net");
    // A freshly derived server with no .mcp.json entry yet drifts.
    assert!(drifts(&i, None));
    assert!(!drifts(&i, Some(&derive_server(&i))));
}

#[test]
fn bridge_requires_localhost_health_url() {
    let dir = tempdir().unwrap();
    write_manifest(
        dir.path(),
        "bad",
        r#"
[integration]
id = "bad"
kind = "bridge"
[bridge]
compose = "docker-compose.yml"
health_url = "http://10.0.0.5:8080/health"
[shim]
command = "node"
"#,
    );
    assert!(load(dir.path(), "bad").is_err());
}

#[test]
fn sync_writes_warrenservers() {
    let dir = tempdir().unwrap();
    write_manifest(dir.path(), "whatsapp", WHATSAPP);
    let ids = sync_mcp(dir.path(), "ws").unwrap();
    assert_eq!(ids, vec!["whatsapp".to_string()]);
    let loaded = crate::mcp_file::load_servers(dir.path(), "ws").unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].command, "node");
    assert!(!drifts(
        &load(dir.path(), "whatsapp").unwrap(),
        Some(&loaded[0])
    ));
}

#[test]
fn container_status_parses_ndjson_and_array() {
    let nd = r#"{"Name":"vendeai-whatsapp-bridge","Service":"whatsapp-bridge","State":"running"}"#;
    let cs = container_status(nd, Some("vendeai-whatsapp-bridge"));
    assert!(cs.running);
    let arr = r#"[{"Name":"x","State":"exited"}]"#;
    assert!(!container_status(arr, None).running);
    assert_eq!(container_status("", None).state, "absent");
}
