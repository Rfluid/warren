---
title: "CLI: warren doctor"
status: design
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: docs/engineering/doctor.md
owner: "@rfluid"
tags: [manuals, cli, doctor, design]
---

# `warren doctor`

> **Status: design (command not yet shipped).** Design:
> [`docs/engineering/doctor.md`](../../docs/engineering/doctor.md). Overview:
> [`../doctor.md`](../doctor.md).

Check whether a workspace is well-formed, and fix what's safely fixable.

## `warren doctor <workspace>`

```bash
warren doctor work
# ✔ mcp.warren-entry           .mcp.json wires warren (WARREN_WORKSPACE=work)
# ✖ mcp.proxy-entries-match    whatsapp is registered but not proxied in .mcp.json   [fix]
# ⚠ mcp.no-unwrapped-outward   discord__delete_message is not in approval_tools      [agent]
# ...
# 1 error, 1 warning — exit 1
```

- Prints one line per check: `status  id  detail  [fix|agent]`.
- `[fix]` = deterministic, resolvable with `warren doctor fix`.
- `[agent]` = needs the workspace agent; the prompt is printed (copy it to the agent).
- **Exit non-zero** if any check is a failure — usable in CI / pre-flight scripts.

## `warren doctor fix <workspace> <check-id>`

```bash
warren doctor fix work mcp.proxy-entries-match
# rewrote .mcp.json: added proxy entry for 'whatsapp'
```

Only valid for `[fix]` (deterministic) checks. For `[agent]` checks, run the printed
prompt against the workspace agent instead (it calls `doctor_fix` over MCP).

## Surfaces

Same operation in the [UI Doctor tab](../doctor.md) and via the agent's MCP
`doctor_check` / `doctor_fix` tools ([`../mcp.md`](../mcp.md)). The CLI is the reference
surface — it reaches 100% of the engine's doctor ops.
