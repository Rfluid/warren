---
title: Repos
status: current
version: 0.1.0
last_updated: 2026-06-16
last_verified: 2026-06-17
source_refs:
  - path: Cargo.toml
  - path: docs/architecture.md
owner: "@rfluid"
tags: [context, repos]
---

# Repos

**Warren** is a local-first orchestrator that runs Claude Code agents against
chosen communications (WhatsApp/Discord/Jira) and repos, keeping the human in
the loop on any outward action. Single Cargo workspace at
`/home/rfluid/development/warren`. Rust orchestration, GPUI desktop UI.

Full picture: `docs/vision.md` + `docs/architecture.md`.

## Crates

| Path | Crate | Purpose |
|---|---|---|
| `crates/warren-types` | `warren-types` | Shared domain types. |
| `crates/warren-core`  | `warren-core`  | Orchestration engine (registry, scheduler, approval, runner, docker, api). |
| `crates/warren-cli`   | `warren-cli`   | `warren` binary. |
| `crates/warren-ui`    | `warren-ui`    | GPUI desktop app. |

## Top-level layout

| Path | Purpose |
|---|---|
| `crates/` | Rust workspace members. |
| `docs/` | Project docs (vision, architecture, data-model, roadmap, open-questions). |
| `.agent/` | Agent workspace (context, memory, audit, skills). |
| `framework/` | Vendored portable agent framework (from Astervia/wacraft). |
| `.warren/` | Local rebuildable state — SQLite working DB + memory recall index (gitignored; durable tables are committed as text). |

## Status

Roadmap **Steps 1–4 implemented** (registry + SQLite store git-synced as text,
scheduler + agent runner, sensor/cursor plumbing, approval queue + actuators +
git sync), with `warren-ui` as a text dashboard until GPUI is pinned and the
docker supervisor wired for Step 6. See `docs/roadmap.md` → Status. Step 0 / Q1
(live multi-subscription auth) is still the open spike.

## Relationship to wacraft

The framework under `framework/` was installed from
`/home/rfluid/development/Astervia/wacraft/framework` (v0.1.1). Warren is an
independent project, not a wacraft component.
