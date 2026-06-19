---
title: "CLI: warren run & tick"
status: current
version: 0.2.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/runner.rs
  - path: crates/warren-ui/src/app/state.rs
owner: "@rfluid"
tags: [manuals, cli, agent, scheduler]
---

# `warren run` & `warren tick`

The two commands that actually launch the workspace agent.

## `warren run <workspace> <prompt>`

Run the workspace agent once with an ad-hoc prompt — this is "talk to warren"
(flow F6) from the CLI.

```bash
warren run work "summarize today's open tasks and suggest the next one"
```

- Runs the agent's command with the **workspace folder as cwd**, so it picks up
  that folder's `.agent/` contract (memory, skills, context).
- The prompt is passed headless: `<agent-command> -p "$WARREN_PROMPT"` (the
  prompt rides in an env var, so no shell-escaping headaches).
- stdout is printed; a non-zero exit fails the command.
- The run is logged to `.agent/audit/runs/` in the workspace (flow F9).

### Session identity (Claude Code only)

For a **Claude Code** agent, warren mints a session up front and launches
`<agent-command> --session-id <uuid> --name "manual run" -p "$WARREN_PROMPT"`.
Because warren knows the id before the agent runs, the run is **addressable**:

- The id is printed (`session <uuid> — resume: claude -r <uuid>`), recorded in
  the audit entry, and exported as `WARREN_SESSION_ID` to the agent — so the
  `warren-mcp` it spawns can attribute the tasks/approvals it creates to it.
- Resume the exact session with `claude -r <uuid>` **from the workspace folder**
  (Claude buckets sessions by working directory).
- `--name` labels the session in Claude's `/resume` picker. `warren tick` names
  each session after the **schedule** that fired it.

Non–Claude Code agents are launched unchanged (these flags are Claude-specific).

> **Headless vs interactive.** `warren run` is the *headless one-shot* (it appends
> `-p`). For a back-and-forth session, run the agent yourself in a terminal at the
> workspace folder **without** `-p`. The desktop app's **Talk to warren** box no
> longer runs a headless prompt — it reveals the workspace folder and shows the
> resolved launch command to copy, so you start the interactive session yourself
> (`state.workspace_launch` / `state.reveal_workspace`).

## `warren tick <workspace>`

Run one scheduler tick: fire every schedule that is **due now**.

```bash
warren tick work
# ran nightly-deps (sch_01HX…) → success=true
#   session 5f3c… — resume: claude -r 5f3c… (in the workspace folder)
# (or) no schedules due
```

Each due schedule runs the agent with the schedule's command as its prompt
(same mechanics as `run`). Warren has **no daemon** — nothing fires unless you
tick. For unattended operation, wire `tick` to a scheduler you own:

```cron
# every 15 minutes, tick the work workspace
*/15 * * * * /home/me/.local/bin/warren tick work >> ~/warren-tick.log 2>&1
```

## Agent command resolution & multi-subscription

The command comes from the workspace's agent (registry), falling back to the
default agent, then to bare `claude`. The command carries its own login/config,
so per-workspace Claude subscriptions are achieved by giving each workspace an
agent whose command sets an isolated config dir, e.g.:

```
CLAUDE_CONFIG_DIR=~/.warren/creds/work claude
```

> The credential-dir wiring is in place, but verifying the live
> multi-subscription auth mechanics against a real Claude subscription is still
> an open spike (roadmap Step 0 / Q1).

## Testing without a live agent

Override the command entirely with `WARREN_AGENT_CMD` — handy for dry runs:

```bash
WARREN_AGENT_CMD=echo warren tick work
WARREN_AGENT_CMD=echo warren run work "hello"
```
