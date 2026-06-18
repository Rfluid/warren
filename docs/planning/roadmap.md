---
title: Warren — build roadmap
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-ui/src/app.rs
owner: "@rfluid"
tags: [docs, roadmap]
---

# Build roadmap

Ordered so each step produces something runnable and de-risks the next.

## Step 0 — verify multi-subscription auth (spike)
Confirm how to run distinct Claude subscriptions per workspace on one machine
(isolated config/credential dirs). Blocks the per-workspace credential model.
→ `docs/open-questions.md` Q1.

## Step 1 — warren-core skeleton
Workspace registry + SQLite + local API. `warren workspace add|list`.

## Step 2 — scheduler + agent runner
Run a Claude agent on a cron tick inside a workspace; log its output. No
sensors yet — prove the runner + credential resolution work.

## Step 3 — first sensor (Discord)
Official API, easiest. Poll bound channels with a cursor → write `Task`s into
the workspace task list.

## Step 4 — approval queue + first actuator (git commit)
Wire the gate end to end: brain proposes `git.commit` → `ApprovalRequest` →
human approves → it fires → logged to the workspace git repo.

## Step 5 — GPUI UI
Workspace switcher, approval queue (approve/reject), proposed-task list.
Thin client over the local API.

## Step 6 — docker supervisor + WhatsApp bridge
Core brings up/down/restarts the unofficial-API compose with health checks.
Add the WhatsApp sensor + a `whatsapp.send` actuator defaulted to `RequireHuman`.

## Later
Jira sensor; richer approval policies; per-repo scheduled maintenance tasks;
cross-workspace dashboards.

## Status

**Steps 1–4 implemented** (2026-06-17), plus the scaffolding for 5–6:

- **Step 1 ✅** — `warren-core` engine: machine-local workspace registry
  (`$WARREN_HOME/registry.json`) + per-workspace SQLite store
  (`.warren/state.db`) serialized to git-tracked text (`state/*.json`, D1=b).
  In-process `Engine` is the API boundary (Q5: in-process for v1). CLI:
  `warren workspace add|list|show|remove` with folder scaffolding + first commit.
- **Step 2 ✅** — scheduler (`EveryMinutes` / `DailyAt` UTC) + agent runner
  (`claude -p` headless, isolated `CLAUDE_CONFIG_DIR` per credential;
  `WARREN_AGENT_CMD` override). `warren tick` / `warren run`.
- **Step 3 ◐** — sensor trait + cursor plumbing (`poll` advances persisted
  cursors); pull-only by construction. Real Discord adapter is the remaining
  work (fixture sensor covers the cursor logic in tests).
- **Step 4 ✅** — approval queue end to end: `propose → decide → auto-fire | queue
  | forbid`, `approve`/`reject`, actuators (`git.commit`, `task.*`,
  `memory.write`, outward `*.send` → git-tracked outbox). **Outward sends can
  never be `Auto`** (enforced in `approval::decide`, covered by tests).
- **Step 5 ✅** — `warren-ui` is a real **GPUI desktop app** (`gpui = "0.2.2"` from
  crates.io — published crate, no Zed monorepo clone): workspace switcher sidebar +
  add form, tabbed panes (Approvals approve/reject/edit-draft, Tasks state + trust,
  Schedules add/remove/tick, Sensors, Sync & docker health), status bar. Thin client
  over `Engine`. The text dashboard remains as the `--no-default-features` fallback
  (`just ui` = desktop, `just ui-text` = fallback).
- **Step 6 ◐** — docker supervisor (`up`/`down`/`restart`/`status`) is wired;
  the WhatsApp bridge compose + adapter is the remaining work.

Git sync engine (F8): `commit` (export-text-first) / `push` / `pull --rebase`
with conflict surfacing + DB rebuild (D3). Roadmap **Step 0 / Q1** (real
multi-subscription auth spike) is still open — the credential-dir wiring is in
place but the auth mechanics need verifying against a live Claude subscription.
