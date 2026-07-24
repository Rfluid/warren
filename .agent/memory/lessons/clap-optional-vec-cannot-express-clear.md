---
id: clap-optional-vec-cannot-express-clear
type: lesson
title: "clap's Option<Vec<T>> distinguishes untouched from replace, but not from clear"
status: current
version: 0.1.0
last_updated: 2026-07-07
last_verified: 2026-07-07
discovered: 2026-07-07
source_task: 2026-07-07-001-brief-create-ui-and-edit-engine-cli-mcp-ui
source_refs:
  - path: crates/warren-cli/src/cli.rs
  - path: crates/warren-mcp/src/tools/workspace.rs
owner: "@rfluid"
confidence: high
tags: [cli, clap, mcp, edit-semantics]
supersedes: ~
---

# clap's `Option<Vec<T>>` distinguishes untouched from replace, but not from clear

## What
For a "partial update" command (`feed edit`, `queue_edit`, `workflow_update`)
where an optional repeatable flag (`--tag`) must mean "field absent ⇒ leave
untouched", `Option<Vec<String>>` with `#[arg(long = "tag")]` works for
"flag omitted" vs "flag given with N values" — but clap requires **at least
one value per occurrence**, so there is no CLI syntax for "flag given, zero
values" (i.e. explicitly clear the collection to empty). Confirmed by testing
`warren feed edit ws id --tag` → `error: a value is required for '--tag
<TAGS>' but none was supplied`.

MCP tools built on raw JSON don't have this gap: `args.get("tags").map(|_|
str_vec(args, "tags"))` cleanly distinguishes "key absent" from `"tags": []`.

## Why it matters
Don't burn time trying to make the CLI side support a zero-value clear via
`num_args(0..)` — that changes the flag from repeatable (`--tag a --tag b`) to
single-occurrence multi-value (`--tag a b`), which breaks consistency with the
sibling `create`/`post` command's flag style. It's a real, permanent CLI/MCP
asymmetry, not a bug to fix.

## How to apply
When adding an "edit in place" command with an optional collection field:
document the asymmetry (CLI can't clear, MCP can via explicit `[]`) rather than
contorting the CLI grammar. Point users at the MCP tool (or remove+recreate) for
the clear case. See [[feed-brief-third-output-class]] for the surface-parity
pattern this command mirrors.
