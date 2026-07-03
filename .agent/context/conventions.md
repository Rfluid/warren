---
title: Conventions
status: current
version: 0.1.1
last_updated: 2026-07-03
last_verified: 2026-07-03
source_refs:
  - path: Cargo.toml
  - path: docs/product/user-flows.md
  - path: docs/engineering/mcp-proxy.md
  - path: docs/engineering/doctor.md
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-core/src/engine.rs
owner: "@rfluid"
tags: [context, conventions]
---

# Conventions

## Language & layout

- **Rust**, edition 2021, single Cargo workspace. Shared deps pinned in
  `[workspace.dependencies]` and inherited via `dep.workspace = true`.
- Crate naming: `warren-*`. Binaries: `warren` (cli), `warren-mcp` (agent MCP
  server), `warren-ui`.
- `rustfmt` defaults; `clippy` clean before commit.
- **No giant files.** Target ~600 lines per `.rs` file; a file over ~1000 lines
  is a bug to fix, not a fact to accept. When a module outgrows that, split it
  into a directory (`foo.rs` root + `foo/*.rs` submodules, 2018-style — no
  `mod.rs`), grouped by cohesive concern (one type/impl group, one pane, one
  command group — not alphabetically or by line count). The root re-exports so
  every external call site keeps its existing path; only widen visibility
  (`pub(crate)`/`pub(super)`) as far as a move actually requires.
- **Tests live beside, not inside, the logic file.** `#[cfg(test)] mod tests;`
  in the module root pointing at a sibling `tests.rs` (or
  `#[path = "<mod>_tests.rs"]` for small flat modules) — never an inline
  `mod tests { ... }` block padding out the file you're trying to read. See
  [`small-focused-modules`](../memory/patterns/small-focused-modules.md).

## Architecture invariants (do not violate)

1. **Sensors never act.** Observation code holds no actuator capability.
2. **No actuator fires without passing the approval queue.** Trust is
   two-class: outward comms always `RequireHuman` (draft → human edit →
   approve → send on wire; never silent); internal work `Auto` by default,
   toggled per task. See `docs/product/user-flows.md`.
3. **SQLite is the durable store, git-synced as text.** Durable tables are
   serialized to diffable files and committed; the `.db` rebuilds on pull. Only
   the memory recall index is ephemeral. (Replaces the old git-durable /
   SQLite-ephemeral split.)
4. **Secrets never enter git.** Reference credentials by `CredentialRef.name`.
5. **Workspace is the isolation boundary.** Per-workspace config, sensors,
   policy, credential/subscription, git remotes. The per-workspace `warren-mcp`
   server cannot reach across workspaces. The **global `warren-mcp` mode**
   (`WARREN_WORKSPACE=*`) is a sanctioned control plane that *does* cross
   workspaces (manage/create workspaces + per-workspace tools via a `workspace`
   arg) — but invariant 2 still holds there: **no approve/reject, ever**.
6. **Comms reach the agent only through warren-proxied MCP servers.** The agent
   talks to `warren-mcp` (incl. its `proxy <server>` mode), never directly to an
   upstream comms MCP. A direct, un-proxied upstream entry in `.mcp.json` bypasses
   warren's scope + gate and is a bug (doctor flags it). See
   `docs/engineering/mcp-proxy.md`.
7. **Any workspace-setup change adds a doctor check.** New setup (MCP server,
   credential, entrypoint, sync wiring) must add/update a `DoctorCheck` so the failure
   mode is observable + fixable. Reviewers reject setup changes that ship no check. See
   `docs/engineering/doctor.md`.

## Surface parity (do not skip)

`warren-core`'s `Engine` is the single source of truth; three surfaces consume
it: **CLI** (`warren`), **UI** (`warren-ui`), **MCP** (`warren-mcp`, the agent).

When you add or change functionality on ANY surface, you MUST evaluate the other
two for applicability before the task is done. Functionality is meant to be
consistent across surfaces — a feature reachable from the UI should be reachable
from the CLI and (where appropriate) the MCP, and vice-versa.

Checklist for a new/changed operation:

1. **Add it to the `Engine`** first (the API boundary), not to a surface.
2. **CLI** — expose it as a command/flag (`crates/warren-cli`). The CLI is the
   reference surface: it should always reach 100% of engine ops.
3. **UI** — expose it in the relevant pane (`crates/warren-ui`) unless it is
   inherently non-graphical.
4. **MCP** — expose it as a tool (`crates/warren-mcp`) **unless** safety forbids
   it. The agent may read and *propose*, but NEVER approve/reject or otherwise
   bypass the human gate (invariant 2). Cross-workspace access is also barred.
5. **Any deliberate omission must be justified in code comments + docs** (e.g.
   "MCP omits `queue.approve` because the agent must not self-approve"). Silent
   gaps are bugs; documented gaps are decisions.

Reviewing a change that touches one surface? Check the others were considered.
Same rule applies to pagination, filters, and error semantics — keep them
consistent across surfaces.

## Commit messages

Conventional Commits: `feat`/`fix`/`chore`/`docs`/`refactor`/`perf`/`test`,
optional scope, imperative tone. Example: `feat(core): add workspace registry`.

## Docs discipline

Every doc (in `docs/` and `.agent/`) carries YAML frontmatter with
`last_verified` + `source_refs`. When you touch code a doc references, refresh
those fields. Run `framework/scripts/doc-staleness.py` to find drift.

## Task lifecycle

Non-trivial work follows the framework lifecycle: open a task with
`framework/scripts/new-task.sh`, write `plan.md`, log `steps.md`, close with
`outcome.md`. See root `AGENTS.md`.
