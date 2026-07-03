//! The tool surface warren exposes to the workspace agent over MCP.
//!
//! Scope is deliberate (see `manuals/mcp.md`): the agent can **read** workspace
//! state, **manage** its own tasks/schedules, and **propose** actuator calls —
//! but it can NOT approve or reject. Outward sends still pass the human gate via
//! the UI/CLI; an agent that could self-approve would defeat the whole point of
//! the approval queue. So `queue.approve` / `queue.reject` are intentionally
//! absent here.
//!
//! Every tool here operates on the single workspace this server was launched for
//! (`$WARREN_WORKSPACE`); tools take no workspace argument, which keeps the
//! per-workspace isolation boundary intact — the agent cannot reach across
//! workspaces.
//!
//! [`list_global`] / [`call_global`] (in [`global`]) are the **global management**
//! surface (`WARREN_WORKSPACE` unset or `*`): manage workspaces/agents/MCP servers
//! and run any per-workspace tool with a `workspace` arg. It is privileged on
//! purpose (a control plane), but the human gate still holds there too — no
//! approve/reject.

mod global;
mod helpers;
mod workspace;

pub use global::{call_global, list_global};
pub use workspace::{call, list};
