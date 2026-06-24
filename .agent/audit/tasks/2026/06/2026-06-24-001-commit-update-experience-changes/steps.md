---
task_id: 2026-06-24-001-commit-update-experience-changes
---

# Steps

- Inspected the full unstaged diff and untracked `crates/warren-ui/src/updater.rs`; no changes were pre-staged.
- Identified one cohesive feature: a CLI update command plus a desktop release-check chip with machine-local dismissal state. Keep core, CLI, UI, dependency, lockfile, and focused tests together to preserve surface parity.
- `cargo fmt --check` initially reported formatting differences in CLI/UI files. Ran `cargo fmt` to normalize the existing change set.
- Validation passed: `cargo test -p warren-ui --no-default-features`, `cargo test -p warren-ui`, `cargo test -p warren-cli`, `cargo test -p warren-core`, and `cargo test -p warren-types`.
