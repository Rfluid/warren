---
id: small-focused-modules
type: pattern
title: Warren rejects giant .rs files — split into concern-grouped module dirs
status: current
version: 0.1.0
last_updated: 2026-07-03
last_verified: 2026-07-03
discovered: 2026-07-03
source_task: 2026-07-03-001-document-module-size-convention-after-big-file-refactor
source_refs:
  - path: .agent/context/conventions.md
  - path: crates/warren-ui/src/app.rs
  - path: crates/warren-core/src/engine.rs
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-types/src/lib.rs
owner: "@rfluid"
confidence: high
tags: [rust, code-organization, refactor]
---

# Warren rejects giant .rs files — split into concern-grouped module dirs

## What
Warren had accumulated several 1000+ line `.rs` files (`warren-ui/src/app.rs`
4163 lines, `warren-cli/src/main.rs` 1782, `warren-core/src/engine.rs` 1134,
`warren-types/src/lib.rs` 1098, plus similarly oversized `store.rs`,
`registry.rs`, `markdown.rs`, `state.rs`, `text_input.rs`, `tools.rs`). All
were split into `foo.rs` root + `foo/*.rs` submodule directories (2018-style,
no `mod.rs`), grouped by cohesive concern — one pane, one command group, one
type/impl family — not by line count or alphabetically. Root files keep `mod`
declarations and `pub use` re-exports so every external call site is
unaffected; only the minimum visibility widening (`pub(crate)`/`pub(super)`)
needed for the split compiles. All 12 inline `#[cfg(test)] mod tests { ... }`
blocks across the workspace moved to sibling `tests.rs` files in the same
pass. Target: ~600 lines per file, nothing over ~1000. Zero logic changes —
this was a pure structural move, verified with `cargo build`/`test`/`clippy`
per crate plus a full `scripts/pre-pr.sh` pass at the end.

## Why it matters
A single file mixing many concerns (rendering + event handling + state
mutation, or every CLI command in one match) is slow to navigate, produces
noisy diffs (an unrelated change touches a 4000-line file), and invites more
of the same — each addition takes the path of least resistance and appends to
whatever file is already open. This is a standing preference, not a one-time
cleanup: the convention in `.agent/context/conventions.md` exists so new code
doesn't quietly regrow a monolith between now and the next audit.

## How to apply
- Before adding a sizeable chunk of new code to an existing file, check its
  line count. If it's already near ~600 or would cross it, split first (new
  submodule for the new concern, or extract an existing cohesive chunk) rather
  than appending.
- When splitting: identify concern boundaries from the file's own structure
  (don't invent artificial ones), move code verbatim, re-export from the root,
  widen visibility only as far as required, then verify with
  `cargo build`/`test`/`clippy` for the touched crate(s).
- Tests always go in a sibling file (`tests.rs` or `<mod>_tests.rs`), never
  inline in the logic file.
- If a file must temporarily exceed ~600 lines because a genuine seam doesn't
  exist yet (e.g. one large cohesive `impl` block), that's acceptable — but
  say so in review rather than silently letting it grow further.
