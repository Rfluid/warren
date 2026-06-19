---
title: Warren — user flows
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-types/src/lib.rs
  - path: docs/product/vision.md
  - path: docs/engineering/data-model.md
owner: "@rfluid"
tags: [docs, user-flows, product]
---

# Warren — user flows

What the human actually does, end to end. This doc fixes product behavior
*before* any functionality is coded. Where it disagrees with `vision.md`,
`architecture.md`, or `data-model.md`, this doc is the newer decision and those
docs are being reconciled to it (see "Reconciliation" at the bottom).

## Surfaces

Every flow is reachable from **both** UI and CLI. Three ways in:

- **UI** (GPUI desktop) — panes: workspace switcher, approval queue, task list,
  schedules, sync/health. Click-driven.
- **CLI** (`warren`) — same operations, scriptable.
- **Agent** — you talk to the workspace agent directly (terminal/chat), with the
  workspace's MCPs + skills loaded. This is how you tackle tasks, give feedback,
  and reshape schedules conversationally.

The agent is **agent-agnostic**: each workspace is a folder carrying `.agent/`
plus `AGENT.md` / `AGENTS.md` / `CLAUDE.md` entrypoints (same shape as this
repo). Warren provisions and syncs that folder; "talking to warren" = running
your agent inside it.

## Core objects

| Object | What it is | Where it lives |
|---|---|---|
| **Workspace** | Isolation boundary: folder + git remote + credential + bound sensors + policy + agent contract (`.agent/`). | Folder, git-synced. |
| **Task** | A unit of work (from a message, or one-off). Has state, can be tackled by warren or by you. Replaces the old "ProposedTask / todo". | SQLite, git-synced as text (see D1). |
| **Draft** | An outward message warren composed (e.g. a WhatsApp reply). You edit it, then approve to send. | Approval queue (SQLite, git-synced). |
| **Approval** | A gated actuator call. Outward sends always gate here. | SQLite, git-synced. |
| **Memory** | Facts, your comms patterns, lessons — MD files plus a rebuildable index for recall. | MD in git; index local/ephemeral. |
| **Audit** | Per-task trail of exactly what warren did (like `.agent/audit/`). | Folder, git-synced. |
| **Schedule** | Cron-like entries that run agent work in the workspace. | SQLite, git-synced. |

## Trust model (two classes, two defaults)

The single most important product rule.

1. **Outward comms** (reply to boss on WhatsApp, post to Discord) →
   **always RequireHuman**. Warren drafts; you see and edit the exact text;
   on approve, **warren sends it on the wire**. No silent outward send, ever.
2. **Repo / file / task work** (triage issues, dep update, edit the task list,
   write memory) → **default auto** (skip-permissions). Toggle to
   require-approval **per task** when you want a checkpoint. Toggle via UI/CLI.

> Note: this flips the old `vision.md` global default of `RequireHuman`. The new
> default is per-class, not global. Outward stays gated; internal work runs.

---

## F1 — Onboarding: add a workspace

1. UI "Add workspace" / `warren workspace add`.
2. Pick a **folder** (new or existing) → registered in warren config.
3. Set a **git remote**. Warren will auto-commit/push the workspace to it.
4. Pick the **credential/subscription** for this workspace's agent.
5. Warren scaffolds the folder: `.agent/`, agent entrypoints, SQLite DB, memory,
   audit dirs — then makes the first commit + push.
6. **Bind sensors** (next flow). Until bound, the agent observes nothing.

Workspaces are isolated: own config, own sensors, own policy, own credential,
own remote. Switching workspace switches everything.

## F2 — Bind a sensor (choose what warren sees)

1. UI sensors pane / `warren sensor add`.
2. Pick kind (Discord / WhatsApp / Jira) and **specific channels/chats**.
3. Warren reads **all messages in the chosen channels** — and **only** those.
   Never all channels, never anything unbound.
4. For unofficial-API sensors (WhatsApp), warren brings up the integration
   container and health-checks it.

## F3 — Daily loop: observe → propose

The background heartbeat. No clicks required for warren to do its part.

1. Scheduler tick → sensor pulls new messages in bound channels since last cursor.
2. Agent reads them against workspace memory (your patterns, prior context).
3. Agent produces two kinds of output:
   - **Outward followups** → a **draft** in the approval queue (F4).
   - **Work items** → new/updated **tasks** in the task list (F5).
4. UI surfaces the new drafts + tasks. You pull to the UI by notification or on
   your own schedule (no forced interruption).

## F4 — Outward followup: draft → edit → send

1. Approval queue shows warren's draft reply + the source message + why.
2. You **edit the text inline** (or accept as-is).
3. **Approve** → warren **sends it on the wire** via the integration.
   **Reject** → it vanishes. **Feedback** → text goes to the agent, which
   learns (writes memory) and may revise the draft.
4. The fired send is logged to the audit trail.

## F5 — Task lifecycle

1. Task appears (from F3, or you create one, or you ask the agent to).
2. You choose:
   - **Tackle with warren** — click "tackle" or ask the agent. Agent works the
     task in the workspace. Internal work runs under the auto default; outward
     steps still gate through F4.
   - **Do it yourself** — mark/track manually.
3. **Feedback on a task** → agent revises the task or deletes it, using memory.
4. On completion → task closed, **audit entry** written, workspace committed.

Per-task control: when creating/configuring a task you can set
**auto-commit** vs **ask-for-approval** for that task's actions.

## F6 — Talk to warren (interactive)

1. Run the workspace agent **interactively in a terminal** at the workspace
   folder (MCPs + skills loaded; the `.agent/` contract loads from cwd). The
   desktop app's **Talk to warren** box (collapsed by default — click the header
   to expand) helps you start it: **Reveal in file
   manager**, plus **Copy command** / **Copy path** for the resolved launch
   command (no `-p` flag = interactive). It does *not* run a headless prompt for
   you — the headless one-shot is the CLI's `warren run` (flow F5 / manuals).
2. Use it to: tackle a specific task, ask it to update the task list, reshape a
   schedule, draft something, or just ask questions.
3. Anything novel → warren updates **workspace memory** (facts, your comms
   patterns). Memory is MD (diffable, in git) + a rebuildable recall index.

## F7 — Scheduling

1. Schedules pane lists all entries (next-run, what runs).
2. Modify a schedule by **editing in the pane** or by **telling the agent**
   ("run issue triage at 7am", "stop the nightly dep update").
3. Example scheduled work: **nightly dependency update**, **issue triage**.
4. Scheduled task output follows the task's own commit/approval setting
   (auto-commit, or land in the approval/task surface for review).

## F8 — Sync (git as transport)

Auto by default; fully manual on demand.

- **Auto-commit** — on milestones (task created/closed, approval resolved,
  outward send fired, config/memory change) **plus** a debounced 10s-idle
  catch-all. Default on; toggle UI/CLI.
- **Auto-push** — after each commit, debounced ~30s to batch bursts. Default on;
  toggle.
- **Auto-pull** — on app start, on window focus, and ~60s poll. Default on;
  toggle.
- **Manual buttons** — Commit, Push, Pull (Sync) available as one-click.

**Durable state is committed as text** (D1=b): SQLite content is serialized to
diffable files (SQL dump / per-row text) and the `.db` is rebuilt locally on
pull. Keeps git human-readable and mergeable across devices.

**Conflict (D3):** auto-pull halts on conflict, **surfaces the path**. You
resolve in your editor or with your agent, then resume sync. No automatic
last-write-wins clobber.

## F9 — Audit: what did warren do?

1. For any task (or the workspace), fetch its audit trail — same shape as
   `.agent/audit/`: plan, steps, outcome.
2. Tells you exactly what warren did, decisions, and dead ends. Git-synced.

## F10 — Trust toggle

1. Per workspace and per task, view current trust setting in UI/CLI.
2. Toggle internal work between **auto** and **require-approval**.
3. Outward comms class **cannot** be toggled to silent-send — it always gates
   through F4. (Safety invariant.)

---

## Cloud-split (structural, not v1)

V1 runs entirely local. But the design keeps a hard **API boundary** between
core and every surface/worker so that later you can run UI/CLI/some agents
locally while integrations, schedules, and other agents run in the cloud. A
task/schedule/sensor must be **location-agnostic**: same contract whether it
executes local or remote.

## Reconciliation (docs to update to match this)

- `vision.md` — replace global `RequireHuman` default with the two-class trust
  model; add send-on-wire, git-as-sync-transport, cloud-split as structural.
- `data-model.md` — SQLite is now **durable and git-synced as text** (not
  ephemeral); add **Task** and **Draft**; the recall index stays the only
  rebuildable/ephemeral piece.
- `architecture.md` — actuator classes + always-gated outward send; git sync
  engine (commit/push/pull + conflict surfacing); location-agnostic boundary.
- `open-questions.md` — D1/D2/D3 resolved; record the resolutions.
- `crates/warren-types/src/lib.rs` — `ProposedTask` → `Task` with state;
  default `ApprovalDecision` is class-dependent, not globally `RequireHuman`.
</content>
</invoke>
