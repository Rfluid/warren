# Warren — task runner. Run `just` (or `just --list`) to see all recipes.
# Local-first agent orchestrator; see docs/ and AGENTS.md.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Where dev/demo recipes keep their sandbox (gitignored). Override: `just home=/tmp/x demo`.
home := justfile_directory() / ".dev/warren-home"

# Show available recipes (default).
default:
    @just --list

# ── Build ──────────────────────────────────────────────────────────────

# Compile the whole workspace (debug).
build:
    cargo build --workspace

# Compile optimized release binaries.
release:
    cargo build --workspace --release

# Type-check fast without producing binaries.
check:
    cargo check --workspace --all-targets

# ── Run ────────────────────────────────────────────────────────────────

# Run the `warren` CLI. Example: `just run workspace list`.
run *ARGS:
    cargo run -q -p warren-cli -- {{ARGS}}

# Run the `warren` CLI against the dev sandbox home ({{home}}).
dev *ARGS:
    WARREN_HOME="{{home}}" cargo run -q -p warren-cli -- {{ARGS}}

# Run the warren-mcp server for a workspace (stdio JSON-RPC; for debugging).
# Example: `just mcp work` then type/pipe JSON-RPC lines.
mcp WORKSPACE:
    WARREN_WORKSPACE={{WORKSPACE}} cargo run -q -p warren-mcp

# Launch the warren-ui GPUI desktop app (thin client over warren-core).
ui:
    cargo run -q -p warren-ui

# Launch the no-GPU text dashboard fallback (no display/font stack needed).
ui-text:
    cargo run -q -p warren-ui --no-default-features

# Run one scheduler tick for a workspace. Example: `just tick work`.
tick WORKSPACE:
    cargo run -q -p warren-cli -- tick {{WORKSPACE}}

# ── Quality ────────────────────────────────────────────────────────────

# Run all tests.
test:
    cargo test --workspace

# Lint with clippy; warnings are errors.
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Format the code.
fmt:
    cargo fmt --all

# Verify formatting without changing files.
fmt-check:
    cargo fmt --all -- --check

# Everything CI would check: format, lint, test.
ci: fmt-check lint test

# Open the rustdoc for warren-core.
doc:
    cargo doc -p warren-core --no-deps --open

# Run every CI check locally before opening a PR (check-only, mirrors CI).
# Pass --fix to auto-apply fmt + clippy fixes: `just pre-pr --fix`.
pre-pr *args:
    bash scripts/pre-pr.sh {{args}}

# ── Install / release ──────────────────────────────────────────────────

# Build + install Warren to ~/.local/bin. Forwards installer flags (e.g.
# `just install --mode release --version v1.2.3`). Restrict to a subset with
# `--components cli,ui` (default: all of cli,mcp,ui).
install *args:
    ./install.sh {{args}}

# Windows install (run from PowerShell). Forwards installer flags.
install-windows *args:
    powershell -ExecutionPolicy Bypass -File scripts/install.ps1 {{args}}

# Reinstall on top of an existing install (uninstall, then install). Flags are
# forwarded to both steps, so `just update --components cli` updates only the CLI.
update *args:
    just uninstall {{args}}
    just install {{args}}

update-windows *args:
    just uninstall-windows {{args}}
    just install-windows {{args}}

# Remove installed Warren binaries (workspace data + WARREN_HOME kept). Restrict
# to a subset with `--components cli,ui` (default: all).
uninstall *args:
    ./uninstall.sh {{args}}

uninstall-windows *args:
    powershell -ExecutionPolicy Bypass -File scripts/uninstall.ps1 {{args}}

# Bump changed-crate + master-crate versions ahead of a release tag.
# Forwards flags (e.g. `just prepare-release --dry-run`).
prepare-release *args:
    bash scripts/prepare-release.sh {{args}}

# Regenerate the Warren app icon set (PNG/ICO/ICNS) from scripts/gen-icons.py.
# Needs Pillow: `pip install pillow`. Commit the results under
# crates/warren-ui/assets/icons/.
gen-icons:
    python3 scripts/gen-icons.py

# Build native desktop installers (.app/.dmg, .deb/.AppImage, NSIS .exe) that
# register Warren as a desktop app. Needs cargo-packager:
# `cargo install cargo-packager --locked`. Output: dist-bundles/.
# Forwards flags (e.g. `just package --formats deb`).
package *args:
    cargo packager --release -p warren-ui --out-dir "{{justfile_directory()}}/dist-bundles" {{args}}

# ── Project docs / framework ───────────────────────────────────────────

# Regenerate the audit task index.
audit-index:
    bash framework/scripts/audit-index.sh

# Report documentation drift (frontmatter / source_refs).
doc-staleness:
    python3 framework/scripts/doc-staleness.py

# Open a new framework audit task. Example: `just new-task "fix the thing"`.
new-task TITLE:
    bash framework/scripts/new-task.sh "{{TITLE}}"

# ── Demo / housekeeping ────────────────────────────────────────────────

# End-to-end walkthrough in a throwaway sandbox (gate, outbox, schedule, git).
demo: build
    #!/usr/bin/env bash
    set -euo pipefail
    BIN="{{justfile_directory()}}/target/debug/warren"
    TMP="$(mktemp -d)"
    export WARREN_HOME="$TMP/home"
    WS="$TMP/work"
    run() { echo -e "\n\$ warren $*"; "$BIN" "$@"; }
    run workspace add work "$WS" --name "Work"
    run sensor add work discord 123456
    run task add work "Triage inbox" --detail "from #general" --source "sensor:discord#123456"
    run queue propose work git.commit --payload '{"message":"feat: warren change"}'
    run queue propose work whatsapp.send --payload '{"to":"boss"}' --draft "Hi boss, on it." --reason "reply to msg 42"
    APR="$("$BIN" queue list work | awk 'NR==1{print $1}')"
    run queue approve work "$APR" --draft "Hi boss, handled it."
    echo -e "\n# outbox (the simulated wire):"; cat "$WS/state/outbox.jsonl"
    run schedule add work nightly "run dep update" --every-minutes 1
    WARREN_AGENT_CMD=echo "$BIN" tick work
    echo -e "\n# git history:"; git -C "$WS" log --oneline
    echo -e "\nDemo sandbox: $TMP (remove when done)"

# Reset the dev sandbox home ({{home}}).
reset-dev:
    rm -rf "{{home}}"
    @echo "removed {{home}}"

# Remove build artifacts.
clean:
    cargo clean
