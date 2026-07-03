---
task_id: 2026-07-03-001-document-module-size-convention-after-big-file-refactor
---

# Steps

- Prior turn split every >1000-line `.rs` file in the workspace into module
  directories (warren-ui `app.rs`/`markdown.rs`/`state.rs`/`text_input.rs`,
  warren-core `engine`/`store`/`registry`/`doctor`/`runner`/`integration`,
  warren-cli `main.rs`, warren-types `lib.rs`, warren-mcp `tools.rs`), verified
  with `cargo build`/`test`/`clippy` per crate and a full
  `scripts/pre-pr.sh` pass. No logic changed.
- This task codifies that as a standing convention so it doesn't regress.
- Added a "No giant files" / "tests live beside, not inside" rule to
  `.agent/context/conventions.md`.
- Added memory pattern `small-focused-modules` capturing the concrete numbers
  (before/after line counts) as precedent, indexed in `.agent/memory/INDEX.md`.
- Added a short pointer + refreshed `source_refs` in
  `docs/engineering/architecture.md`.
