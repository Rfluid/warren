//! Per-workspace memory **recall index** — the scalable retrieval layer over the
//! Markdown memory.
//!
//! The MD files under `<repo>/.agent/memory/**` are the source of truth (diffable,
//! git-synced). This module derives a full-text search index from them so the agent
//! can recall facts/patterns/lessons by *content* instead of loading every file into
//! context. It is the "rebuildable recall index" the architecture reserves at
//! `<repo>/.warren/index/` (gitignored, the only ephemeral piece — see
//! `docs/engineering/data-model.md`).
//!
//! Backed by SQLite FTS5 (BM25-ranked), which the `bundled` rusqlite build compiles
//! in. The index never enters git: it is rebuilt from the MD on demand. Three things
//! keep it fresh:
//!   - bootstrap rebuilds it when a workspace is scaffolded ([`crate::registry`]);
//!   - `memory.write` upserts the touched file ([`crate::actuators`]);
//!   - reads self-heal: [`Engine::memory_search`] rebuilds first if disk drifted from
//!     the index (catches MD pulled in via git), and the doctor flags the drift.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::Result;

const SCHEMA: &str = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS memory_fts USING fts5(
    path UNINDEXED,
    body,
    tokenize = 'porter unicode61'
);
"#;

/// One search hit, newest-relevance first. `score` is the raw BM25 value (lower =
/// more relevant); callers usually just preserve the returned order.
#[derive(Debug, Clone, Serialize)]
pub struct MemoryHit {
    pub path: String,
    pub snippet: String,
    pub score: f64,
}

/// Cheap content fingerprint used to decide whether the index is stale: document
/// count plus total character length. Char-based on both sides so multi-byte UTF-8
/// never reads as drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexStats {
    pub docs: usize,
    pub chars: usize,
}

/// The recall index for a single workspace.
pub struct MemoryIndex {
    conn: Connection,
    repo_path: PathBuf,
}

impl MemoryIndex {
    /// Directory holding the MD source of truth (git-synced).
    pub fn memory_dir(repo_path: &Path) -> PathBuf {
        repo_path.join(".agent").join("memory")
    }

    /// Directory holding the recall index (gitignored, ephemeral).
    pub fn index_dir(repo_path: &Path) -> PathBuf {
        repo_path.join(".warren").join("index")
    }

    /// Path to the FTS5-backed index db.
    pub fn db_path(repo_path: &Path) -> PathBuf {
        Self::index_dir(repo_path).join("memory.db")
    }

    /// Open (creating if needed) the recall index for a workspace. Does not rebuild;
    /// call [`rebuild`](Self::rebuild) or [`sync_if_stale`](Self::sync_if_stale).
    pub fn open(repo_path: impl AsRef<Path>) -> Result<Self> {
        let repo_path = repo_path.as_ref().to_path_buf();
        std::fs::create_dir_all(Self::index_dir(&repo_path))?;
        let conn = Connection::open(Self::db_path(&repo_path))?;
        conn.execute_batch(SCHEMA)?;
        Ok(MemoryIndex { conn, repo_path })
    }

    /// Drop and rebuild the whole index from the MD on disk. Returns the doc count.
    /// Idempotent and cheap (memory corpora are small).
    pub fn rebuild(&self) -> Result<usize> {
        let docs = disk_docs(&self.repo_path)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM memory_fts", [])?;
        for (rel, body) in &docs {
            tx.execute(
                "INSERT INTO memory_fts (path, body) VALUES (?1, ?2)",
                params![rel, body],
            )?;
        }
        tx.commit()?;
        Ok(docs.len())
    }

    /// Re-index a single MD file by its path relative to `.agent/memory/`. Used on the
    /// `memory.write` path so the index stays fresh without a full rebuild. Removing a
    /// missing file from the index is also handled (delete-then-maybe-insert).
    pub fn upsert_file(&self, rel: &str) -> Result<()> {
        let rel = normalize_rel(rel);
        self.conn
            .execute("DELETE FROM memory_fts WHERE path = ?1", params![rel])?;
        let abs = Self::memory_dir(&self.repo_path).join(&rel);
        if abs.is_file() {
            if let Ok(body) = std::fs::read_to_string(&abs) {
                self.conn.execute(
                    "INSERT INTO memory_fts (path, body) VALUES (?1, ?2)",
                    params![rel, body],
                )?;
            }
        }
        Ok(())
    }

    /// BM25-ranked full-text search over the memory. `limit <= 0` → default 10.
    /// An empty/whitespace query returns no hits rather than erroring.
    pub fn search(&self, query: &str, limit: i64) -> Result<Vec<MemoryHit>> {
        let Some(match_expr) = build_match(query) else {
            return Ok(Vec::new());
        };
        let lim = if limit <= 0 { 10 } else { limit };
        let mut stmt = self.conn.prepare(
            "SELECT path, snippet(memory_fts, 1, '«', '»', '…', 12), bm25(memory_fts) \
             FROM memory_fts WHERE memory_fts MATCH ?1 ORDER BY bm25(memory_fts) LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![match_expr, lim], |r| {
            Ok(MemoryHit {
                path: r.get(0)?,
                snippet: r.get(1)?,
                score: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Fingerprint of what is currently indexed.
    pub fn indexed_stats(&self) -> Result<IndexStats> {
        let (docs, chars): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(body)), 0) FROM memory_fts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(IndexStats {
            docs: docs.max(0) as usize,
            chars: chars.max(0) as usize,
        })
    }

    /// Rebuild only if the on-disk MD no longer matches the index. Returns whether a
    /// rebuild ran. This makes a fresh checkout / `git pull` self-heal on first read.
    pub fn sync_if_stale(&self) -> Result<bool> {
        if self.indexed_stats()? == disk_stats(&self.repo_path)? {
            return Ok(false);
        }
        self.rebuild()?;
        Ok(true)
    }
}

/// Fingerprint of the MD source of truth on disk (matches [`IndexStats`] units).
pub fn disk_stats(repo_path: &Path) -> Result<IndexStats> {
    let docs = disk_docs(repo_path)?;
    let chars = docs.iter().map(|(_, b)| b.chars().count()).sum();
    Ok(IndexStats {
        docs: docs.len(),
        chars,
    })
}

/// Read every `*.md` under `.agent/memory/`, returning `(rel_path, content)` with
/// forward-slash relative paths. Missing dir → empty (a just-scaffolded workspace).
fn disk_docs(repo_path: &Path) -> Result<Vec<(String, String)>> {
    let root = MemoryIndex::memory_dir(repo_path);
    let mut out = Vec::new();
    if root.is_dir() {
        collect_md(&root, &root, &mut out)?;
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn collect_md(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_md(root, &path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
            if let Ok(body) = std::fs::read_to_string(&path) {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, body));
            }
        }
    }
    Ok(())
}

fn normalize_rel(rel: &str) -> String {
    rel.trim_start_matches("./").replace('\\', "/")
}

/// Turn free-text into a safe FTS5 MATCH expression: each whitespace token becomes a
/// double-quoted phrase (internal quotes doubled) and they are OR-ed for recall. This
/// sidesteps FTS5 query-syntax errors on punctuation like `:` or `-`. Returns `None`
/// when there is nothing to search for.
fn build_match(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .filter(|t| t.chars().any(|c| c.is_alphanumeric()))
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" OR "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(repo: &Path, rel: &str, body: &str) {
        let p = MemoryIndex::memory_dir(repo).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    #[test]
    fn rebuild_search_and_stale_detection() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        write(repo, "facts/models.md", "Pinned model is claude-opus-4-8.");
        write(
            repo,
            "lessons/retry.md",
            "Lesson: retries need jitter to avoid stampede.",
        );

        let idx = MemoryIndex::open(repo).unwrap();
        assert_eq!(idx.rebuild().unwrap(), 2);

        let hits = idx.search("jitter retries", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "lessons/retry.md");
        assert!(hits[0].snippet.contains("jitter"));

        // Empty / punctuation-only queries are safe no-ops, not errors.
        assert!(idx.search("   ", 10).unwrap().is_empty());
        assert!(idx.search(":-)", 10).unwrap().is_empty());

        // Self-heal: a new MD on disk makes the index stale until synced.
        assert!(!idx.sync_if_stale().unwrap());
        write(
            repo,
            "facts/extra.md",
            "Workspace is the isolation boundary.",
        );
        assert!(idx.sync_if_stale().unwrap());
        assert_eq!(idx.search("isolation boundary", 10).unwrap().len(), 1);
    }

    #[test]
    fn upsert_single_file() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        let idx = MemoryIndex::open(repo).unwrap();
        write(repo, "facts/a.md", "alpha content here");
        idx.upsert_file("facts/a.md").unwrap();
        assert_eq!(idx.search("alpha", 10).unwrap().len(), 1);
        // Re-upsert after edit replaces, not duplicates.
        write(repo, "facts/a.md", "beta content now");
        idx.upsert_file("facts/a.md").unwrap();
        assert!(idx.search("alpha", 10).unwrap().is_empty());
        assert_eq!(idx.search("beta", 10).unwrap().len(), 1);
    }
}
