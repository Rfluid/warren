//! One module per command group; each exposes its handler fn.

pub(crate) mod agent;
pub(crate) mod doctor;
pub(crate) mod feed;
pub(crate) mod integration;
pub(crate) mod mcp;
pub(crate) mod queue;
pub(crate) mod schedule;
pub(crate) mod session;
pub(crate) mod sync;
pub(crate) mod task;
pub(crate) mod timer;
pub(crate) mod update;
pub(crate) mod workflow;
pub(crate) mod workspace;

pub(crate) use agent::agent;
pub(crate) use doctor::doctor;
pub(crate) use feed::feed;
pub(crate) use integration::integration;
pub(crate) use mcp::mcp;
pub(crate) use queue::queue;
pub(crate) use schedule::schedule;
pub(crate) use session::session;
pub(crate) use sync::sync;
pub(crate) use task::task;
pub(crate) use timer::timer;
pub(crate) use update::update;
pub(crate) use workflow::workflow;
pub(crate) use workspace::workspace;
