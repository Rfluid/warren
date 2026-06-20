---
title: "Warren — workspace doctor"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-core/src/doctor.rs
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-mcp/src/tools.rs
  - path: docs/engineering/mcp-proxy.md
owner: "@rfluid"
tags: [docs, architecture, doctor]
---

# Workspace doctor

> **Status: implemented** (roadmap Step 9, 2026-06-19). Check ids below match
> `crates/warren-core/src/doctor.rs`.

## Why

Every feature that touches workspace setup (the MCP proxy, wrapped servers,
credentials, git remote, the `.agent/` contract) adds another way a workspace can be
**subtly wrong** — a missing `.mcp.json` proxy entry silently bypasses the gate, a
missing `.gitignore` line leaks secrets, a stale entrypoint confuses the agent. Doctor
is the single place that answers "**is this a well-formed warren workspace?**" and,
where it safely can, fixes it.

## Model

```rust
struct DoctorReport { checks: Vec<DoctorCheck> }

struct DoctorCheck {
    id: String,                 // stable, e.g. "mcp.proxy-entries-match-registry"
    title: String,              // human summary
    severity: Severity,         // Info | Warn | Error
    status: Status,             // Ok | Warn | Fail
    detail: String,             // what exactly is wrong (paths, values)
    fix: Fix,                   // how to resolve
}

enum Fix {
    None,                       // informational
    Deterministic,             // engine.doctor_fix(ws, check_id) resolves it
    AgentPrompt(String),       // not safely automatable → ready-to-paste agent prompt
}
```

Engine API (the boundary; surfaces are thin over it):

- `engine.doctor(ws) -> DoctorReport`
- `engine.doctor_fix(ws, check_id) -> Result<String>` (only for `Fix::Deterministic`)

## Initial checks

| id | Checks | Fix |
|---|---|---|
| `mcp.warren-entry` | `.mcp.json` exists and wires `warren` with the correct `WARREN_WORKSPACE`. | Deterministic (rewrite). |
| `mcp.proxy-entries-match-registry` | every warren-wrapped `McpServer` (`warrenServers`) has a `proxy` entry under `mcpServers`. | Deterministic (regenerate). |
| `mcp.direct-servers` | informational: lists direct (non-warren) MCP servers the agent reaches without the proxy (e.g. read-only HTTP MCPs). **Allowed** — gate/scope don't apply; never fails. | None. |
| `mcp.no-unwrapped-outward` | no upstream outward tool is left out of `approval_tools` (security). | AgentPrompt (needs human judgment on classification). |
| `mcp.scope.<id>` | each wrapped server restricts conversations via an **enforceable** scope (`chats`/`channels`); warns when a gated server has no scope, or declares a scope warren can't enforce (advisory only). | AgentPrompt (set an enforceable scope). |
| `mcp.upstream-on-path` | each `McpServer.command` resolves on `PATH`. | AgentPrompt (install/fix command). |
| `mcp.upstream-reconnect-safe` | server is flagged reconnect-safe (re-spawn-on-approve assumption). | AgentPrompt. |
| `contract.entrypoints` | `AGENTS.md` / `AGENT.md` / `CLAUDE.md` present. | Deterministic (scaffold). |
| `git.ignore-secrets` | `.gitignore` has `credentials/` + `.warren/`. | Deterministic (append). |
| `store.state-rebuildable` | `state/` exists and the `.db` rebuilds from it. | AgentPrompt. |
| `git.remote-sane` | remote set (if expected); not mid-conflict/rebase. | AgentPrompt. |
| `agent.command-resolves` | the agent launch command + credential dir resolve. | AgentPrompt. |

The list is **expected to grow** — see the extensibility contract.

## Deterministic fix vs agent prompt

- **Deterministic** → a green **Fix** button (UI) / `warren doctor fix <check>` (CLI).
  Warren rewrites the file / appends the line / scaffolds the entrypoint. Safe, no
  judgment needed.
- **Non-deterministic** → the check carries an `AgentPrompt(String)`: a ready,
  specific instruction. The UI renders it as a **Zed-style selectable code block with a
  copy button** (generalize the clipboard helper already in
  `crates/warren-ui/src/app.rs render_agent_box` into a reusable `code_block_with_copy`).
  The user pastes it to the workspace agent; the agent runs `doctor_check` /
  `doctor_fix` over MCP and self-heals. This is the loop that closes the gap between
  "warren found a problem" and "the problem is fixed" without warren guessing.

## Three surfaces (conventions surface-parity)

Engine first, then:

- **CLI** — `warren doctor <ws>` (print report, exit non-zero if any `Fail`);
  `warren doctor fix <ws> <check>`. CLI is the reference surface (100% of engine ops).
- **MCP** — `doctor_check` + `doctor_fix` tools (`crates/warren-mcp/src/tools.rs`).
  These are **internal** ops on the local store, so per the
  `destructive-op-mcp-parity` pattern they belong on MCP — they neither send outward
  nor bypass the human gate. This is what lets the copy-prompt loop work.
- **UI** — a **Doctor** tab: one row per check (status dot, title, detail), a **Fix**
  button for deterministic checks, and the copy-block for agent-prompt checks. A
  top-level "Run doctor" + summary count.

## Extensibility contract (an invariant)

> **Any change that adds or alters workspace setup MUST add or update a doctor check.**

Recorded as conventions invariant (7) and memory pattern `doctor-extensibility`. Doctor
is only useful if it stays exhaustive; a setup feature without a check is an
unobservable failure mode. Reviewers reject setup changes that ship no check.

## See also

- `docs/engineering/mcp-proxy.md` — the proxy/scope/gate design doctor protects.
- `manuals/doctor.md` — using doctor across the three surfaces.
- `.agent/memory/patterns/doctor-extensibility.md`.
