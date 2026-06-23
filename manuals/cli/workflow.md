---
title: "CLI: warren workflow"
status: current
version: 0.2.0
last_updated: 2026-06-22
last_verified: 2026-06-22
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/scheduler.rs
owner: "@rfluid"
tags: [manuals, cli, workflow]
---

# `warren workflow`

A **workflow** is a named, reusable agent prompt: the prompt (and any extra
agent flags) you want to run, stored once and runnable any time — on demand
(`workflow run`) or on a clock (a [schedule](schedule.md) references it by id).

## `workflow add <workspace> <name> <command>`

```bash
warren workflow add work nightly-deps "run the dependency update"
warren workflow add work triage "triage new issues" --arg --dangerously-skip-permissions
warren workflow add work review "review the PR" --agent codex
```

| Flag | Meaning |
|---|---|
| `--arg <FLAG>` | Extra CLI flag for the agent binary; repeatable. |
| `--agent <ID>` | Agent backend that runs this workflow (default: the workspace's agent). See [agent.md](agent.md). |

`<command>` is the prompt the agent receives.

## `workflow list <workspace>`

```bash
warren workflow list work
# wf_01HX…  nightly-deps  agent=(workspace) cmd="run the dependency update" args=[]
```

## `workflow update <workspace> <id>`

Edit name, command, and/or flags in place.

```bash
warren workflow update work wf_01HX… --name nightly-deps --command "update + test deps"
warren workflow update work wf_01HX… --arg --dangerously-skip-permissions
warren workflow update work wf_01HX… --clear-args     # drop all agent flags
warren workflow update work wf_01HX… --agent codex    # pin a backend
warren workflow update work wf_01HX… --clear-agent    # back to the workspace's agent
```

| Flag | Meaning |
|---|---|
| `--name <NAME>` | New name. |
| `--command <CMD>` | New prompt. |
| `--arg <FLAG>` | Replace the agent flags; repeatable. |
| `--clear-args` | Empty the agent flags (pass with no `--arg`). |
| `--agent <ID>` | Set the agent backend that runs this workflow. |
| `--clear-agent` | Clear the override (run with the workspace's agent). |

## `workflow run <workspace> <id>`

Run the workflow once, immediately, in a detached interactive session (resumable
with `claude -r <id>`).

```bash
warren workflow run work wf_01HX…
```

## `workflow remove <workspace> <id>`

```bash
warren workflow remove work wf_01HX…
```

Refused if a schedule still references the workflow — remove the schedule first.
