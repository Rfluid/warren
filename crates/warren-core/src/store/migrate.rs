use rusqlite::{params, Connection};

use crate::error::Result;
use crate::util::new_id;

/// Convert a pre-workflows `schedules` table (inline `command`/`args`) into the
/// workflow model: extract one workflow per schedule and rewrite the table to
/// reference it via `workflow_id`. Idempotent — a no-op once migrated (detected
/// by the absence of the legacy `command` column).
pub(super) fn migrate_legacy_schedules(conn: &Connection) -> Result<()> {
    let legacy: bool = conn
        .prepare("SELECT 1 FROM pragma_table_info('schedules') WHERE name='command'")?
        .exists([])?;
    if !legacy {
        return Ok(());
    }
    // Ensure add-on columns exist so the read below never fails on very old DBs.
    let _ = conn.execute(
        "ALTER TABLE schedules ADD COLUMN args TEXT NOT NULL DEFAULT '[]'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE schedules ADD COLUMN wake INTEGER NOT NULL DEFAULT 0",
        [],
    );
    conn.execute_batch(
        "CREATE TABLE schedules_v2 (
            id          TEXT PRIMARY KEY,
            name        TEXT NOT NULL,
            spec        TEXT NOT NULL,
            workflow_id TEXT NOT NULL,
            agent_ref   TEXT,
            enabled     INTEGER NOT NULL DEFAULT 1,
            wake        INTEGER NOT NULL DEFAULT 0,
            last_run    INTEGER,
            created_at  INTEGER NOT NULL
        );",
    )?;
    // (id, name, spec, command, args, enabled, wake, last_run, created_at)
    type LegacyRow = (
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
        Option<i64>,
        i64,
    );
    let rows: Vec<LegacyRow> = {
        let mut stmt = conn.prepare(
            "SELECT id,name,spec,command,args,enabled,wake,last_run,created_at FROM schedules",
        )?;
        let v = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get::<_, Option<String>>(4)?
                        .unwrap_or_else(|| "[]".into()),
                    r.get(5)?,
                    r.get::<_, Option<i64>>(6)?.unwrap_or(0),
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        v
    };
    for (id, name, spec, command, args, enabled, wake, last_run, created_at) in rows {
        let wf_id = new_id("wf");
        conn.execute(
            "INSERT INTO workflows (id,name,command,args,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?5)",
            params![wf_id, name, command, args, created_at],
        )?;
        conn.execute(
            "INSERT INTO schedules_v2 (id,name,spec,workflow_id,enabled,wake,last_run,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, name, spec, wf_id, enabled, wake, last_run, created_at],
        )?;
    }
    conn.execute_batch("DROP TABLE schedules; ALTER TABLE schedules_v2 RENAME TO schedules;")?;
    Ok(())
}
