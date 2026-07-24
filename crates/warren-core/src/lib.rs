//! Warren orchestration engine.
//!
//! Ties sensors, the brain, and actuators together while enforcing the approval
//! gate. The public entrypoint is [`engine::Engine`] — the narrow, serializable
//! API boundary that every surface (CLI now, GPUI UI / cloud workers later)
//! talks to (see `docs/engineering/architecture.md`, `docs/planning/roadmap.md`).
//!
//! The five non-negotiable invariants (`.agent/memory/patterns/architecture-invariants.md`):
//!   1. Sensors never act ([`sensors`] exposes no actuator).
//!   2. No actuator fires without passing the queue; outward `*.send` can never
//!      be `Auto` (enforced in [`approval::decide`]).
//!   3. SQLite is durable, git-synced as text ([`store`] export/import).
//!   4. Secrets never enter git (the agent's command owns its login/config dir,
//!      kept outside the repo; `credentials/` and `.warren/` are gitignored in
//!      every scaffolded workspace).
//!   5. Workspace is the isolation boundary ([`registry`]).

pub mod actuators;
pub mod approval;
pub mod docker;
pub mod doctor;
pub mod engine;
pub mod error;
pub mod integration;
pub mod mcp_client;
pub mod mcp_file;
pub mod memory;
pub mod registry;
pub mod runner;
pub mod scheduler;
pub mod sensors;
pub mod sessions;
pub mod store;
pub mod sync;
pub mod toolpath;
mod util;

pub use engine::Engine;
pub use error::{Error, Result};

/// The local API the UI and CLI talk to (loopback / in-process).
///
/// V1 is in-process: surfaces link [`Engine`] directly. The boundary is kept
/// narrow and serializable so it can later sit behind a loopback socket (Q5)
/// without callers changing — that is what makes the cloud-split structural.
pub mod api {
    pub use crate::engine::Engine;
}

// Re-export the domain types so downstream crates can depend on warren-core alone.
pub use warren_types as types;
