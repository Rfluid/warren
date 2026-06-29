---
task_id: 2026-06-29-004-add-markdown-rendered-raw-toggle
---

# Steps

<chronological log of decisions, dead ends, key actions>
- Loaded relevant UI state and render sites.
- Found three markdown render surfaces: task details, Feed brief bodies, and
  workflow prompts.
- Added `AppState::raw_markdown` keyed by `task:<id>`, `brief:<id>`, and
  `workflow:<id>`.
- Added `markdown::render_source` to display original markdown as selectable,
  horizontally scrollable source.
- Added a compact top-right Preview/Raw segmented toggle and reusable
  `markdown_view` wrapper in `app.rs`.
- Wired the wrapper into task details, Feed brief bodies, and workflow prompts.
- Removed incidental `cargo fmt` churn to `crates/warren-cli/src/main.rs`.
- Verification passed:
  - `cargo check -p warren-ui`
  - `cargo check -p warren-ui --no-default-features`
  - `cargo test -p warren-ui`
