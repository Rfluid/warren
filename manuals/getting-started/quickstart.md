---
title: Warren quickstart
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: justfile
owner: "@rfluid"
tags: [manuals, getting-started, quickstart]
---

# Quickstart

From zero to a working workspace, a gated outward send, and a scheduler tick —
in a few minutes. Assumes `warren` is installed
([install.md](install.md)). To keep your real `~/.warren` untouched while you
learn, prefix everything with `--home /tmp/warren-demo`.

## 1. Register a workspace

```bash
warren --home /tmp/warren-demo workspace add work ~/warren/work --name "Work"
```

This scaffolds the folder (`.agent/`, `state/`, agent entrypoints, `.gitignore`),
opens its SQLite store, and makes the first git commit. The agent defaults to the
built-in `claude` agent. See [../cli/workspace.md](../cli/workspace.md).

## 2. Create a task

```bash
warren --home /tmp/warren-demo task add work "Triage inbox" --detail "from #general"
warren --home /tmp/warren-demo task list work
```

Tasks are internal work → **auto** trust by default. Add `--checkpoint` to make
one require approval. See [../cli/task.md](../cli/task.md).

## 3. See the safety gate (outward send)

Outward sends **always** queue, never auto-fire:

```bash
# Agent proposes a WhatsApp reply (here we simulate it with `queue propose`):
warren --home /tmp/warren-demo queue propose work whatsapp.send \
    --payload '{"to":"boss"}' --draft "Hi boss, on it." --reason "reply to msg 42"

warren --home /tmp/warren-demo queue list work        # shows it Pending
```

Edit the text and approve — Warren sends it on the wire (v1 wire = a local
git-tracked `state/outbox.jsonl`):

```bash
ID=$(warren --home /tmp/warren-demo queue list work | awk 'NR==1{print $1}')
warren --home /tmp/warren-demo queue approve work "$ID" --draft "Hi boss, handled it."
cat ~/warren/work/state/outbox.jsonl
```

Compare: an internal `git.commit` proposal **auto-fires** (no gate):

```bash
warren --home /tmp/warren-demo queue propose work git.commit \
    --payload '{"message":"feat: warren change"}'
```

Full walkthrough: [../guides/approval-workflow.md](../guides/approval-workflow.md).

## 4. Schedule recurring work and tick it

```bash
warren --home /tmp/warren-demo schedule add work nightly "run dep update" --every-minutes 1
WARREN_AGENT_CMD=echo warren --home /tmp/warren-demo tick work
```

`tick` fires every due schedule by running the workspace agent with the
schedule's command as its prompt. `WARREN_AGENT_CMD=echo` stubs the agent so you
can see the wiring without a live Claude call. See
[../cli/schedule.md](../cli/schedule.md) and
[../cli/run-and-tick.md](../cli/run-and-tick.md).

## 5. Sync

```bash
warren --home /tmp/warren-demo sync status work
warren --home /tmp/warren-demo sync commit work --message "chore: snapshot"
# warren --home /tmp/warren-demo sync push work     # if a --remote was set
```

See [../guides/sync.md](../guides/sync.md).

## Next

- Wrap a comms MCP (sensor/actuator) → [../mcp-servers.md](../mcp-servers.md), [../cli/mcp-servers.md](../cli/mcp-servers.md)
- Check the workspace is well-formed → [../doctor.md](../doctor.md)
- Use the desktop UI instead of the CLI → [../ui/desktop.md](../ui/desktop.md)
- Understand the concepts → [../concepts.md](../concepts.md)

> Tip: the one-shot `just demo` runs steps 1–4 in a throwaway sandbox and prints
> the outbox and git history.
