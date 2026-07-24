---
title: "Workspace doctor — keep a workspace well-formed"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-core/src/doctor.rs
  - path: docs/engineering/doctor.md
owner: "@rfluid"
tags: [manuals, doctor]
---

# Doctor

> Design: [`docs/engineering/doctor.md`](../docs/engineering/doctor.md). CLI:
> [`cli/doctor.md`](cli/doctor.md).

`warren doctor` answers one question: **is this a well-formed warren workspace?** It
checks the `.mcp.json` wiring (gate-safe?), the `.agent/` contract, `.gitignore`
secrets hygiene, the durable store, git remote, the agent command, and every registered
MCP server. Where it can fix something safely, it offers a button; where it can't, it
hands you an agent prompt.

## Three ways to run it

- **UI — Doctor tab.** One row per check (status dot + detail). Deterministic problems
  show a **Fix** button. Non-deterministic ones show a **copyable agent prompt** in a
  Zed-style selectable code block (click to copy).
- **CLI** — [`cli/doctor.md`](cli/doctor.md): `warren doctor <ws>` (report; non-zero
  exit on any failure), `warren doctor fix <ws> <check>`.
- **Agent (MCP)** — `doctor_check` / `doctor_fix` tools. This is what powers the
  self-heal loop below.

## Two kinds of fix

| Kind | What happens |
|---|---|
| **Deterministic** | Warren knows the exact fix (rewrite `.mcp.json`, append a `.gitignore` line, scaffold a missing entrypoint). One click / `warren doctor fix`. |
| **Agent prompt** | The fix needs judgment (classify an unknown tool, install a missing command, resolve a git conflict). Doctor gives you a ready prompt to **copy and paste to the workspace agent**, which runs `doctor_fix` over MCP and fixes it. |

## The copy → agent → self-heal loop

1. Doctor reports a non-deterministic problem with an agent prompt.
2. Click **copy** (the block is selectable, like a code block on github.com).
3. Paste it to the workspace agent (see [`cli/run-and-tick.md`](cli/run-and-tick.md) for
   launching an interactive session).
4. The agent runs `doctor_check`/`doctor_fix` through warren's MCP, makes the change,
   and re-checks. You stay the approver for anything outward.

## Why doctor grows over time

Every feature that adds workspace setup **must** add a doctor check (a hard convention —
`.agent/context/conventions.md` invariant 7). So as warren gains wrapped MCP servers,
credentials, and more, doctor stays the one place that tells you what's wrong and,
increasingly, fixes it for you.

## See also

- [`mcp-servers.md`](mcp-servers.md) — registering/wrapping MCPs (doctor verifies them).
- [`docs/engineering/doctor.md`](../docs/engineering/doctor.md) — the check model + list.
