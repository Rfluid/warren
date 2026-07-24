---
title: "CLI: warren doctor"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: docs/engineering/doctor.md
owner: "@rfluid"
tags: [manuals, cli, doctor]
---

# `warren doctor`

> Design: [`docs/engineering/doctor.md`](../../docs/engineering/doctor.md). Overview:
> [`../doctor.md`](../doctor.md).

Check whether a workspace is well-formed, and fix what's safely fixable.

## `warren doctor check <workspace>`

```bash
warren doctor check work
# ✔ mcp.warren-entry                 warren entry correct
# ✖ mcp.upstream-on-path.whatsapp    `whatsapp-mcp` not found on PATH   [agent]
# ⚠ mcp.no-unwrapped-outward.discord no approval_tools — every tool ungated  [agent]
# ...
# 1 error(s), 1 warning(s)
```

- Prints one line per check: `status  id  detail  [fix|agent]`.
- `[fix]` = deterministic, resolvable with `warren doctor fix`.
- `[agent]` = needs the workspace agent; the prompt is printed (copy it to the agent).
- **Exit non-zero** if any check fails — usable in CI / pre-flight scripts.

## `warren doctor fix <workspace> <check-id>`

```bash
warren doctor fix work mcp.proxy-entries-match-registry
# regenerated .mcp.json from the registry
```

Only valid for `[fix]` (deterministic) checks. For `[agent]` checks, run the printed
prompt against the workspace agent instead (it calls `doctor_fix` over MCP).

## Surfaces

Same operation in the [UI Doctor tab](../doctor.md) and via the agent's MCP
`doctor_check` / `doctor_fix` tools ([`../mcp.md`](../mcp.md)). The CLI is the reference
surface — it reaches 100% of the engine's doctor ops.
