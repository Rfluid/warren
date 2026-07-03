//! Shared domain types for Warren.
//!
//! These model the three core concerns kept deliberately separate
//! (see `docs/engineering/architecture.md`):
//!   - **Sensors** observe communications (pull-only, never act).
//!   - **Actuators** perform side effects (gated by the approval queue).
//!   - **Brain** = Claude agents that read sensor output and propose actuator calls.
//!
//! Persistence rule: durable state (tasks, approvals, schedules, config) lives
//! in SQLite and is **git-synced as text** — serialized to diffable files and
//! the `.db` rebuilt locally on pull. The only ephemeral, rebuildable piece is
//! the memory recall index. See `docs/engineering/data-model.md`.

mod agent;
mod approval;
mod doctor;
mod feed;
mod integration;
mod mcp;
mod sensor;
mod task;
mod workflow;
mod workspace;

pub use agent::*;
pub use approval::*;
pub use doctor::*;
pub use feed::*;
pub use integration::*;
pub use mcp::*;
pub use sensor::*;
pub use task::*;
pub use workflow::*;
pub use workspace::*;

pub(crate) fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests;
