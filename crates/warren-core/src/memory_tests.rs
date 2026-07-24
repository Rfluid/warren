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
