---
title: "CLI: warren workflow"
status: current
version: 0.1.0
last_updated: 2026-06-21
last_verified: 2026-06-21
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
```

| Flag | Meaning |
|---|---|
| `--arg <FLAG>` | Extra CLI flag for the agent binary; repeatable. |

`<command>` is the prompt the agent receives.

## `workflow list <workspace>`

```bash
warren workflow list work
# wf_01HX…  nightly-deps  cmd="run the dependency update" args=[]
```

## `workflow update <workspace> <id>`

Edit name, command, and/or flags in place.

```bash
warren workflow update work wf_01HX… --name nightly-deps --command "update + test deps"
warren workflow update work wf_01HX… --arg --dangerously-skip-permissions
warren workflow update work wf_01HX… --clear-args     # drop all agent flags
```

| Flag | Meaning |
|---|---|
| `--name <NAME>` | New name. |
| `--command <CMD>` | New prompt. |
| `--arg <FLAG>` | Replace the agent flags; repeatable. |
| `--clear-args` | Empty the agent flags (pass with no `--arg`). |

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
