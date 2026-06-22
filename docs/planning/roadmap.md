---
title: Warren — build roadmap
status: current
version: 0.1.0
last_updated: 2026-06-21
last_verified: 2026-06-21
source_refs:
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-ui/src/app.rs
  - path: docs/engineering/mcp-proxy.md
  - path: docs/engineering/doctor.md
  - path: docs/engineering/feed.md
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

## Step 3 — ~~first sensor (Discord)~~ → superseded by the MCP proxy (Step 7)
Original plan (in-process Discord adapter + cursor) is **superseded**: sensors become
wrapped upstream MCP servers (Q3 resolved → `docs/engineering/mcp-proxy.md`). The cursor
plumbing built here stays usable as an optional proxy "since" default; the `SensorKind`
enum + `Sensor` trait are slated for removal in Step 7.

## Step 4 — approval queue + first actuator (git commit)
Wire the gate end to end: brain proposes `git.commit` → `ApprovalRequest` →
human approves → it fires → logged to the workspace git repo.

## Step 5 — GPUI UI
Workspace switcher, approval queue (approve/reject), proposed-task list.
Thin client over the local API.

## Step 6 — docker supervisor (+ bridge compose)
Core brings up/down/restarts the unofficial-API compose (e.g. WhatsApp bridge) with
health checks. The bridge is now fronted by an upstream MCP (Step 7), not a warren
adapter.

## Step 7 — MCP proxy gate + wrapped-server registry (NEW; design landed)
`McpServer` + `WrapPolicy` in the registry; `warren-mcp proxy <server>` fronts upstream
comms MCPs; read tools pass through within scope, act tools → `ApprovalRequest`.
`.mcp.json` emits proxy entries. Remove `SensorKind`/`Sensor`. → `mcp-proxy.md`.

## Step 8 — approval-on-tool-call execution (NEW)
`actuators::execute` `mcp:<server>.<tool>` branch + a small MCP **client** in core that
re-spawns the upstream MCP on approve and makes the real call with the edited payload.
Add `ApprovalRequest.feedback` + reject-with-feedback surfaced to the agent.

## Step 9 — workspace doctor (NEW; design landed)
`engine.doctor`/`doctor_fix`; checks + deterministic fixes + agent-prompt fixes; CLI
`warren doctor`, MCP `doctor_check`/`doctor_fix`, UI Doctor tab + copy-block.
→ `doctor.md`. Thereafter every setup change adds a check (conventions invariant 7).

## Step 10 — Feed (read-only agent briefs) (shipped 2026-06-21)
`Brief` type + `feed` table (git-synced as text); a third agent-output class beside
tasks and approvals — digests the agent posts for the human to *read*, never gated.
CLI `warren feed post|list|show|read|remove`, MCP `feed_post`/`feed_list`/`feed_get`/
`feed_delete`, UI Feed tab (unread badge, mark-read, two-step delete). → `feed.md`.

## Later
Jira via MCP; richer `WrapPolicy` scope enforcement (Q3a); fine-grained per-conversation
scope; per-repo scheduled maintenance; cross-workspace dashboards.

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
- **Step 3 ⊘ superseded** — sensor trait + cursor plumbing exist (`poll` advances
  persisted cursors) but the in-process-adapter direction is replaced by the MCP proxy
  (Step 7). `SensorKind`/`Sensor` are deprecated; cursor logic may survive as a proxy
  default.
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

**Steps 7–9 (MCP proxy / approval-on-tool-call / doctor): implemented (2026-06-19).**
- **Step 7 ✅** — `McpServer`/`WrapPolicy` in the registry; `warren-mcp proxy <id>` fronts
  upstream MCPs (reads pass through scoped, act tools → approvals); `.mcp.json` emits
  proxy entries. `is_outward("mcp:*")` keeps every wrapped act tool gated. `SensorKind`
  kept alongside (additive — full removal still pending).
- **Step 8 ✅** — `mcp_client` (stdio JSON-RPC) re-spawns the upstream on approve;
  `actuators::execute` `mcp:*` branch applies the edited draft; `ApprovalRequest.feedback`
  + reject-with-feedback.
- **Step 9 ✅** — `doctor` engine + `warren doctor check|fix` + MCP `doctor_check`/
  `doctor_fix` + UI Doctor tab (Fix buttons + copy-block).

Remaining: `SensorKind`/`Sensor` removal + migration; richer scope enforcement (Q3a);
recommended-MCP pins (`manuals/mcp-servers.md`).
