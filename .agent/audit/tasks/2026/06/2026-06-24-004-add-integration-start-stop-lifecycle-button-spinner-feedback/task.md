---
id: 2026-06-24-004-add-integration-start-stop-lifecycle-button-spinner-feedback
title: add integration start/stop lifecycle + button spinner feedback
status: done
agent: claude-opus-4-8
started: 2026-06-24T17:56:16Z
ended: 2026-06-24T17:56:31Z
inputs:
  - crates/warren-core/src/docker.rs
  - crates/warren-core/src/integration.rs
  - crates/warren-core/src/engine.rs
  - crates/warren-cli/src/main.rs
  - crates/warren-ui/src/app/state.rs
  - crates/warren-ui/src/app.rs
outputs:
  - "warren integration stop/start (CLI + engine + docker primitives)"
  - "Integrations pane: Start/Stop buttons + in-flight spinner feedback"
related_skills: []
followups:
  - "manuals/cli/* + manuals/guides/docker-bridge.md: document stop/start (deferred — docs not touched here)"
tags: [integrations, docker, ui, cli, lifecycle]
---

# Task: add integration start/stop lifecycle + button spinner feedback

## Request
On the Integrations pane, add a `stop` command alongside `up`/`down`. Resolved
to the proper pair `start`/`stop` (docker compose `start`/`stop`): a soft
suspend/resume that keeps the bridge container (and its live session), distinct
from `up`/`down` which create/remove it. Also: explain what "Probe" does, and
give the lifecycle buttons good visual feedback on press (a spinner, like the
refresh buttons have).

## Context loaded
- AGENTS.md task lifecycle + `.agent/` conventions
- Ran concurrently with task 2026-06-24-003 (remove docker sidecar UI/CLI
  surface), which renamed `DockerOp` -> `LifecycleOp` and removed the standalone
  docker panel. Paused UI/CLI edits until that task landed, then built on top.
