---
task_id: 2026-06-30-001-fix-markdown-link-rendering
---

# Steps

- Investigated `collect_inline`; it pushed style state for every `Start` tag and
  popped for every `End` tag. That lets inline link endings and paragraph
  endings get confused, especially around punctuation after a link.
- Confirmed `pulldown-cmark` 0.12 has explicit `TagEnd::{Link, Emphasis,
  Strong, Strikethrough}` variants, so the parser can distinguish inline style
  endings from block/container endings directly.
- Added regression tests and reproduced the screenshot behavior. `pulldown-cmark`
  emits tight list items without `Start(Paragraph)`, so Warren's
  `collect_inline_loose` stopped at `Start(Link)` and left the following period
  to render separately.
- Updated normal and loose inline collection to track inline start/end tags
  explicitly, and removed underline styling from link highlight runs while
  keeping accent color.
- Verified with `cargo test -p warren-ui markdown::tests`,
  `cargo test -p warren-ui`, and `cargo check -p warren-ui`.
