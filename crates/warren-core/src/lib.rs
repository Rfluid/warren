//! Warren orchestration engine.
//!
//! Owns the runtime that ties sensors, the brain, and actuators together while
//! enforcing the approval gate. Skeleton only — module boundaries are fixed,
//! bodies are TODO. See `docs/architecture.md` and `docs/roadmap.md`.

/// Workspace registry: load/list workspaces and resolve their credentials.
pub mod registry {
    //! TODO: load workspace configs, resolve `CredentialRef` to isolated
    //! Claude config dirs (one per subscription).
}

/// Cron-like scheduler. Each tick may run a repo task or poll a sensor.
pub mod scheduler {
    //! TODO: per-workspace schedules; persists cursors so polls are incremental.
}

/// The approval queue — the safety core. No actuator fires without passing here.
pub mod approval {
    //! TODO: enqueue `ApprovalRequest`, apply `ApprovalPolicy`, expose
    //! approve/reject to the UI, execute on approval.
}

/// Agent runner: spawns a Claude agent for a scheduled task in a workspace,
/// with that workspace's credential and permitted sensor/actuator tools.
pub mod runner {
    //! TODO: invoke Claude (headless) with workspace-scoped MCP tool set.
}

/// Docker supervisor: up/down/restart side composes (e.g. WhatsApp bridge),
/// with health checks so the brain can detect and relaunch a dead bridge.
pub mod docker {
    //! TODO: wrap `docker compose` lifecycle + health polling.
}

/// Local API the UI and CLI talk to (loopback only).
pub mod api {
    //! TODO: expose registry, queue, scheduler, docker over a local transport.
}
