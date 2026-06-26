#!/usr/bin/env bash
# Warren uninstall script — Linux + macOS.
#
# Mirrors the `just uninstall` recipe so the README can curl this file
# directly (`curl -fsSL .../uninstall.sh | bash`) without requiring the
# user to have `just` / `cargo` / a cloned checkout.
#
# Removes the Warren binaries from ~/.local/bin. Warren installs no
# autostart units or tray integration; the only extra artifact is the
# Linux desktop entry + icons written by install.sh (ui component).
#
# Restrict the operation to a subset of components with WARREN_COMPONENTS or
# --components (comma-separated: cli,mcp,ui — default: all). Warren ships three
# binaries: cli=warren, mcp=warren-mcp, ui=warren-ui.
#
# Workspace data lives inside each registered workspace and under
# WARREN_HOME (~/.local/share/warren by default) — both are preserved by
# design; remove them by hand if you want a clean slate.

set -euo pipefail

WARREN_COMPONENTS="${WARREN_COMPONENTS:-}"
ALL_COMPONENTS="cli mcp ui"

usage() {
    cat <<'EOF'
Usage: uninstall.sh [options]

Options:
  --components <list>   Comma-separated subset to remove: cli,mcp,ui
                        (cli=warren, mcp=warren-mcp, ui=warren-ui). Default: all.
  -h, --help            Show this help.

Environment equivalents:
  WARREN_COMPONENTS=cli,ui

Install-only flags (--mode/--branch/--version) are accepted and ignored so
`just update` can forward a single arg set to uninstall + install.
EOF
}

# Normalize a comma/space-separated component list to a deduped, validated,
# space-separated list (preserving cli/mcp/ui order). Exits on unknown tokens.
normalize_components() {
    local raw="${1//,/ }" out="" tok comp
    for tok in $raw; do
        case "$tok" in
            cli|mcp|ui) ;;
            *) echo "error: unknown component '$tok' (valid: cli, mcp, ui)" >&2; exit 1 ;;
        esac
    done
    for comp in $ALL_COMPONENTS; do
        case " $raw " in *" $comp "*) out="${out:+$out }$comp" ;; esac
    done
    printf '%s\n' "$out"
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --components|-c)
            [ "$#" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 1; }
            WARREN_COMPONENTS="$2"
            shift 2
            ;;
        # Install-only flags: accepted and ignored so `just update` can pass the
        # same args to uninstall and install.
        --mode|--branch|--version|-v)
            [ "$#" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 1; }
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

if [ -n "$WARREN_COMPONENTS" ]; then
    COMPONENTS="$(normalize_components "$WARREN_COMPONENTS")"
    [ -n "$COMPONENTS" ] || { echo "error: --components selected no components" >&2; exit 1; }
else
    COMPONENTS="$ALL_COMPONENTS"
fi

want_component() {
    case " $COMPONENTS " in *" $1 "*) return 0 ;; *) return 1 ;; esac
}

# Map selected components to their binary names.
BINS=()
want_component cli && BINS+=("warren")
want_component mcp && BINS+=("warren-mcp")
want_component ui  && BINS+=("warren-ui")

case "$(uname -s)" in
    Linux|Darwin)
        # Stop any running process for the selected binaries, then remove them.
        for bin in "${BINS[@]}"; do
            pkill -x "$bin" 2>/dev/null || true
            rm -f "$HOME/.local/bin/$bin"
        done
        # Remove the Linux desktop entry + icons written by install.sh (ui only).
        if want_component ui; then
            data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
            rm -f "$data_home/applications/warren.desktop"
            rm -f "$data_home"/icons/hicolor/*/apps/warren.png
            command -v update-desktop-database >/dev/null 2>&1 \
                && update-desktop-database "$data_home/applications" >/dev/null 2>&1 || true
        fi
        ;;
    MINGW*|MSYS*|CYGWIN*)
        cat >&2 <<'EOF'
error: this script is for Linux/macOS only.

Run the PowerShell uninstaller instead (from PowerShell, not Git Bash):
    iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/uninstall.ps1)
EOF
        exit 1
        ;;
    *)
        echo "warning: unknown OS, removing binaries only" >&2
        for bin in "${BINS[@]}"; do
            rm -f "$HOME/.local/bin/$bin"
        done
        ;;
esac

echo "✔ Removed warren binaries (${COMPONENTS// /, }); workspace data + WARREN_HOME preserved"
