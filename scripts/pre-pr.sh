#!/usr/bin/env bash
# pre-pr.sh — check (and optionally fix) everything locally before pushing a PR.
# Mirrors: quality-and-security.yml, secret_scanning.yml (gitleaks).
# CodeQL (GitHub-only) and SBOM (artifact-only) are intentionally skipped.
#
# Usage: pre-pr.sh [--fix]
#   (default)   check only — clippy runs plain, exactly like CI (-D warnings
#               fails the gate on any lint, auto-fixable or not).
#   --fix       auto-apply what tooling can: cargo fmt --all + clippy --fix,
#               then re-verify clippy plain so an unfixable lint still fails.
#
# Why the re-verify: `cargo clippy --fix` downgrades unfixable lints to
# warnings and exits 0, so on its own it can silently pass a CI failure.
#
# Actions vs checks:
#   rustfmt     → AUTO-FIXES with cargo fmt --all (always; never masks failure)
#   clippy      → --fix only with --fix flag, then always a plain verify pass
#   everything else → check only
#
# Dependency graph (matches CI jobs):
#   Wave 1 (parallel): rustfmt | clippy | test | gitleaks
#   Wave 2:            cargo_audit   <- needs rustfmt + clippy + test
#   Wave 3:            build_release <- needs cargo_audit
#   gitleaks runs freely and never blocks other waves.
set -uo pipefail

FIX=false
for arg in "$@"; do
    case "$arg" in
        --fix) FIX=true ;;
        -h|--help)
            grep '^# ' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0 ;;
        *)
            echo "pre-pr.sh: unknown argument '$arg' (accepts: --fix)" >&2
            exit 2 ;;
    esac
done

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
CYAN='\033[0;36m'; BOLD='\033[1m'; DIM='\033[2m'; RESET='\033[0m'

WORKDIR="$(mktemp -d)"
trap 'rm -rf "$WORKDIR"' EXIT

declare -A PIDS STATUS
declare -a ORDER PENDING

banner() { echo -e "\n${CYAN}${BOLD}── $* ──${RESET}"; }
has_tool() { command -v "$1" &>/dev/null; }

declare -A HINTS
HINTS[rustfmt]="formatting differs from rustfmt — run 'just pre-pr --fix' (or 'cargo fmt --all') and stage the result"
HINTS[clippy]="fix the reported lint failures; run: cargo clippy --workspace --all-targets --locked -- -D warnings"
HINTS[test]="fix the failing tests; run: cargo test --workspace --locked"
HINTS[cargo_audit]="upgrade the vulnerable dependency or ignore an accepted advisory explicitly"
HINTS[gitleaks]="remove the secret from history; see: git-filter-repo or BFG"
HINTS[build_release]="fix compilation errors above; run: cargo build --workspace --release --locked"
HINTS[selectable_text]="render copyable read-only text via app::selectable_text (sel/sel_ident/sel_styled/sel_linked, or the sel_muted/sel_faint wrappers) — never a raw StyledText or a direct SelectableText::new; see docs/engineering/ui-selectable-text.md"

launch() {
    local name="$1"; shift
    ORDER+=("$name")
    PENDING+=("$name")
    local log="${WORKDIR}/${name}.log"
    local sf="${WORKDIR}/${name}.status"
    (
        "$@" > "$log" 2>&1
        echo $? > "$sf"
    ) &
    PIDS["$name"]=$!
    printf "${DIM}  %-14s started${RESET}\n" "$name"
}

mark_skip() {
    local name="$1" reason="$2"
    ORDER+=("$name")
    STATUS["$name"]=skip
    echo -e "\n${YELLOW}${BOLD}┌─ $name${RESET}"
    echo -e "${YELLOW}│${RESET}  skipped — $reason"
    echo -e "${YELLOW}${BOLD}└─ SKIP${RESET}"
}

print_section() {
    local name="$1"
    local code="${STATUS[$name]}"
    local log="${WORKDIR}/${name}.log"
    local color label
    if [[ "$code" -eq 0 ]]; then color="$GREEN"; label="PASS"
    else                          color="$RED";   label="FAIL"
    fi

    echo -e "\n${color}${BOLD}┌─ $name${RESET}"
    if [[ -f "$log" && -s "$log" ]]; then
        while IFS= read -r line; do
            printf "${color}│${RESET}  %s\n" "$line"
        done < "$log"
    fi
    echo -e "${color}${BOLD}└─ $label${RESET}"
    if [[ "$code" -ne 0 && -n "${HINTS[$name]:-}" ]]; then
        echo -e "   ${DIM}hint: ${HINTS[$name]}${RESET}"
    fi
}

flush_completed() {
    local still_pending=()
    for name in "${PENDING[@]+"${PENDING[@]}"}"; do
        local sf="${WORKDIR}/${name}.status"
        if [[ -f "$sf" ]]; then
            wait "${PIDS[$name]}" 2>/dev/null || true
            STATUS["$name"]=$(cat "$sf")
            print_section "$name"
        else
            still_pending+=("$name")
        fi
    done
    PENDING=("${still_pending[@]+"${still_pending[@]}"}")
}

wait_for() {
    while true; do
        flush_completed
        local all_done=true
        for name in "$@"; do
            [[ "${STATUS[$name]+_}" ]] || { all_done=false; break; }
        done
        $all_done && break
        sleep 0.1
    done
}

gate_ok() {
    for name in "$@"; do
        local s="${STATUS[$name]:-1}"
        [[ "$s" =~ ^[0-9]+$ && "$s" -eq 0 ]] || return 1
    done
}

banner "Wave 1 — parallel: rustfmt | clippy | test | gitleaks"

if $FIX; then
    launch rustfmt bash -c '
        cargo fmt --all
        if ! git diff --quiet --exit-code -- . ":(exclude)Cargo.lock"; then
            echo "Formatting updated tracked files."
        else
            echo "all files already properly formatted"
        fi
    '
else
    launch rustfmt cargo fmt --all -- --check
fi

if $FIX; then
    # Auto-fix what clippy can, then verify plain: `--fix` exits 0 on unfixable
    # lints (downgraded to warnings), so the second pass is what actually gates.
    launch clippy bash -c '
        cargo clippy --fix --allow-dirty --workspace --all-targets --locked -- -D warnings || exit
        cargo clippy --workspace --all-targets --locked -- -D warnings
    '
else
    launch clippy cargo clippy --workspace --all-targets --locked -- -D warnings
fi
launch test cargo test --workspace --locked
launch selectable_text ./scripts/check-selectable-text.sh

if has_tool gitleaks; then
    launch gitleaks gitleaks detect --source . -v
else
    mark_skip gitleaks "not installed — https://github.com/gitleaks/gitleaks#installing"
fi

banner "Gate — rustfmt | clippy | test | selectable_text"
wait_for rustfmt clippy test selectable_text

if gate_ok rustfmt clippy test selectable_text; then
    banner "Wave 2 — cargo_audit"
    # RUSTSEC-2026-0194 / -0195 (quick-xml DoS, transitive via gpui's xcb and
    # wayland-scanner deps): both pulled-in crates are already pinned to their
    # latest published release with no upstream fix. Ignored until gpui bumps.
    AUDIT_IGNORE=(--ignore RUSTSEC-2026-0194 --ignore RUSTSEC-2026-0195)
    if cargo audit --version >/dev/null 2>&1; then
        launch cargo_audit cargo audit "${AUDIT_IGNORE[@]}"
    else
        echo "  Installing cargo-audit..."
        cargo install cargo-audit --locked >/dev/null
        launch cargo_audit cargo audit "${AUDIT_IGNORE[@]}"
    fi

    banner "Gate — cargo_audit"
    wait_for cargo_audit

    if gate_ok cargo_audit; then
        banner "Wave 3 — build_release"
        launch build_release cargo build --workspace --release --locked
        wait_for build_release
    else
        mark_skip build_release "cargo_audit failed"
    fi
else
    mark_skip cargo_audit "lint/test gate failed"
    mark_skip build_release "lint/test gate failed"
fi

if [[ ${#PENDING[@]} -gt 0 ]]; then
    banner "Waiting for remaining checks…"
    while [[ ${#PENDING[@]} -gt 0 ]]; do
        flush_completed
        [[ ${#PENDING[@]} -gt 0 ]] && sleep 0.1
    done
fi

echo -e "\n${BOLD}══════════════════════════════════════════${RESET}"
echo -e "${BOLD} Pre-PR Summary${RESET}"
echo -e "${BOLD}══════════════════════════════════════════${RESET}\n"

any_failed=false
for name in "${ORDER[@]}"; do
    s="${STATUS[$name]:-?}"
    if   [[ "$s" == skip ]]; then
        printf "  ${YELLOW}SKIP${RESET}  %s\n" "$name"
    elif [[ "$s" =~ ^[0-9]+$ && "$s" -eq 0 ]]; then
        printf "  ${GREEN}PASS${RESET}  %s\n" "$name"
    else
        printf "  ${RED}FAIL${RESET}  %s\n" "$name"
        printf "        ${DIM}hint: %s${RESET}\n" "${HINTS[$name]:-see output above}"
        any_failed=true
    fi
done

echo ""
if $any_failed; then
    echo -e "${RED}${BOLD}Fix the issues above before opening a PR.${RESET}"
    exit 1
else
    echo -e "${GREEN}${BOLD}All actions completed. Safe to open a PR.${RESET}"
    exit 0
fi
