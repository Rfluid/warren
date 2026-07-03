use warren_types::DoctorReport;

use crate::doctor;
use crate::error::Result;
use crate::memory::{MemoryHit, MemoryIndex};

use super::Engine;

impl Engine {
    // ---- doctor (workspace health) -------------------------------------

    /// Run all workspace health checks (F12).
    pub fn doctor(&self, ws: &str) -> Result<DoctorReport> {
        doctor::run(&self.registry, ws)
    }

    /// Apply a deterministic doctor fix by check id.
    pub fn doctor_fix(&self, ws: &str, check_id: &str) -> Result<String> {
        doctor::fix(&self.registry, ws, check_id)
    }

    // ---- memory recall index -------------------------------------------

    /// BM25 full-text search over the workspace's MD memory. Self-heals first: if the
    /// on-disk MD drifted from the index (e.g. files pulled via git), it rebuilds
    /// before querying so recall is never stale.
    pub fn memory_search(&self, ws: &str, query: &str, limit: i64) -> Result<Vec<MemoryHit>> {
        let repo = self.registry.get(ws)?.repo_path.clone();
        let idx = MemoryIndex::open(&repo)?;
        idx.sync_if_stale()?;
        idx.search(query, limit)
    }

    /// Rebuild the recall index from the MD on disk. Returns the indexed doc count.
    pub fn memory_reindex(&self, ws: &str) -> Result<usize> {
        let repo = self.registry.get(ws)?.repo_path.clone();
        MemoryIndex::open(&repo)?.rebuild()
    }
}
