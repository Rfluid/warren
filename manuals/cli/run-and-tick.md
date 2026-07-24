---
title: "CLI: warren run & tick"
status: current
version: 0.2.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/runner.rs
  - path: crates/warren-core/src/sessions.rs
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
# launched nightly-deps (sch_01HX…)
#   resume: claude -r 5f3c… (in the workspace folder)
#   live:   tmux attach -t warren-work-5f3c…
# (or) no schedules due
```

Warren has **no daemon** — nothing fires unless you tick. For unattended
operation, wire `tick` to a scheduler you own:

```cron
# every 15 minutes, tick the work workspace
*/15 * * * * /home/me/.local/bin/warren tick work >> ~/warren-tick.log 2>&1
```

### Schedules launch interactively + detached (tmux)

Unlike `warren run` (headless `-p`), each due schedule is launched **interactive
and detached** in its own `tmux` session:

```
tmux new-session -d -s warren-<workspace>-<uuid> -c <workspace> \
  <agent-command> --session-id <uuid> --name <schedule> "<prompt>"
```

This matters because Claude Code **excludes headless `-p` runs from the
`claude --resume` picker**. By launching without `-p` (prompt as the positional
argument), the scheduled run is recorded as a normal interactive session that
*does* show up in `claude --resume` — while tmux supplies the PTY the TUI needs
and keeps the session alive after `tick` exits ("fire and forget").

The agent runs inside your **login shell** (`$SHELL -lic`), so the detached
session inherits your full environment — `PATH` to `warren-mcp`, hook tools
(e.g. `rtk`), `node`, version managers, etc. Without this a schedule launched
from a desktop-spawned `warren-ui` would see a bare `PATH` (`/usr/bin:/bin`) and
fail to find anything under `~/.local/bin`, nvm/pyenv, and so on. Set
`WARREN_LOGIN_SHELL=0` to launch the agent command unchanged.

Requirements & caveats:

- **`tmux` must be installed** wherever `tick` runs (incl. cron/systemd).
- The workspace folder must already be **trusted** by Claude (run it once
  interactively there first), or the detached TUI will block on the trust prompt.
  Pass `--arg --dangerously-skip-permissions` on the schedule to bypass the
  permission gate if that fits your trust model.
- Interactive sessions **do not exit on their own** — after finishing the task
  they sit at the prompt. They accumulate until you stop them; manage them with
  `warren session` (below).

## `warren session <list|kill|kill-idle|kill-all> <workspace>`

Inspect and stop the live tmux sessions schedules spawn. **Killing a session
never loses the conversation** — Claude Code writes the transcript incrementally,
so the session stays resumable with `claude -r <id>` after the process is gone.

```bash
warren session list work
# warren-work-5f3c…   idle (12m since activity)  resume: claude -r 5f3c…

warren session kill work 5f3c…              # by Claude session id or tmux name
warren session kill-idle work --idle-minutes 30   # unattached + quiet ≥ 30m
warren session kill-all work
```

- `list` shows each live session, whether a client is attached, minutes since
  last activity, and the `claude -r <id>` resume hint.
- `kill` takes either the Claude **session id** or the full **tmux name**.
- `kill-idle` stops sessions with no attached client and no activity for at least
  `--idle-minutes` (default 30) — i.e. runs that finished and are idling.
- Attach to watch/continue one live: `tmux attach -t warren-<workspace>-<uuid>`.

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
