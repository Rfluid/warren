---
title: Warren — build roadmap
status: current
version: 0.1.0
last_updated: 2026-06-16
last_verified: 2026-06-16
source_refs: []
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
At Step 0 — scaffold + docs committed. No core logic implemented yet
(crates are documented skeletons).
