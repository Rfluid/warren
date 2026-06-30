---
task_id: 2026-06-30-003-add-zed-style-markdown-code-copy-buttons
---

# Steps

- Read Zed's `CopyButton`: it stores a copied timestamp, copies the configured
  string to the clipboard, flips from copy icon to check icon for two seconds,
  and can be visible only on hover.
- Read Zed markdown code block and Mermaid copy placement: code blocks get a
  hover-visible top-right copy control, and Mermaid previews can copy the
  underlying diagram source.
- Added `crates/warren-ui/assets/icons/copy.svg`.
- Added `CodeCopyButton` in Warren's markdown renderer using keyed GPUI state,
  clipboard writes, and a two-second check state.
- Added copy controls to all Warren markdown code blocks and to rendered graph
  previews. Warren uses a header-row placement and group-hover opacity because
  this GPUI version lacks Zed's absolute/`visible_on_hover` helpers.
- Verified with `cargo check -p warren-ui`,
  `cargo test -p warren-ui markdown::tests`, and `cargo test -p warren-ui`.
