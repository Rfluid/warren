use super::*;
use tempfile::tempdir;

/// A pre-workflows DB (inline schedule command/args) migrates on open: each
/// schedule becomes a workflow + a reference, preserving name/spec/last_run.
#[test]
fn legacy_schedules_migrate_to_workflows() {
    let repo = tempdir().unwrap();
    let db_path = WorkspaceStore::db_path(repo.path());
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();

    // Hand-build a legacy DB: schedules carry the prompt inline, no workflows.
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE schedules (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, spec TEXT NOT NULL,
                command TEXT NOT NULL, args TEXT NOT NULL DEFAULT '[]',
                enabled INTEGER NOT NULL DEFAULT 1, wake INTEGER NOT NULL DEFAULT 0,
                last_run INTEGER, created_at INTEGER NOT NULL
            );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO schedules (id,name,spec,command,args,enabled,wake,last_run,created_at)
             VALUES ('sch-1','nightly','{\"every_minutes\":{\"minutes\":60}}',
                     'do the nightly thing','[\"--flag\"]',1,0,42,100)",
            [],
        )
        .unwrap();
    }

    let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();

    let workflows = store.list_workflows().unwrap();
    assert_eq!(workflows.len(), 1, "one workflow extracted");
    let wf = &workflows[0];
    assert_eq!(wf.name, "nightly");
    assert_eq!(wf.command, "do the nightly thing");
    assert_eq!(wf.args, vec!["--flag".to_string()]);

    let schedules = store.list_schedules().unwrap();
    assert_eq!(schedules.len(), 1);
    let s = &schedules[0];
    assert_eq!(s.id, "sch-1");
    assert_eq!(s.name, "nightly");
    assert_eq!(s.workflow_id, wf.id, "schedule references the new workflow");
    assert_eq!(s.last_run, Some(42), "last_run preserved");
    assert_eq!(s.spec.expr, "*/60 * * * *");

    // Re-opening is idempotent — no duplicate workflow.
    drop(store);
    let store2 = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();
    assert_eq!(store2.list_workflows().unwrap().len(), 1);
    assert_eq!(store2.list_schedules().unwrap().len(), 1);
}

/// A fresh checkout whose git-text `schedules.json` predates workflows (no
/// `workflow_id`, inline command/args, no `workflows.json`) rebuilds the DB
/// with a synthesized workflow per schedule.
#[test]
fn legacy_text_state_imports_with_workflows() {
    let repo = tempdir().unwrap();
    let dir = WorkspaceStore::state_dir(repo.path());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("schedules.json"),
        r#"[{"id":"sch-9","name":"weekly","spec":{"daily_at":{"hour":3,"minute":30}},
            "command":"sweep the repo","args":["--yolo"],"enabled":true,"wake":false,
            "last_run":null,"created_at":7}]"#,
    )
    .unwrap();

    // No working DB yet → open() rebuilds it from text via import_text.
    let store = WorkspaceStore::open(&"work".to_string(), repo.path()).unwrap();

    let workflows = store.list_workflows().unwrap();
    assert_eq!(workflows.len(), 1);
    assert_eq!(workflows[0].command, "sweep the repo");
    assert_eq!(workflows[0].args, vec!["--yolo".to_string()]);

    let schedules = store.list_schedules().unwrap();
    assert_eq!(schedules.len(), 1);
    assert_eq!(schedules[0].workflow_id, workflows[0].id);
    assert_eq!(schedules[0].spec.expr, "30 3 * * *");
}
