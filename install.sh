#!/usr/bin/env bash
# Warren installation script — supports two modes:
#
#   * source   — run from a cloned repo: builds the `warren` CLI with cargo,
#                then installs it to ~/.local/bin.
#   * release  — run via `curl | bash`: downloads the latest GitHub release
#                archive for the host, verifies its checksum, then installs.
#
# Warren is a local-first agent orchestrator driven by the `warren` CLI.
# Unlike a tray app, it has no autostart / desktop-launcher wiring: the
# installer just drops the binary on PATH. The scheduler runs when you
# invoke `warren tick` (manually or from cron/systemd-timer you own).
#
# Override detection with WARREN_INSTALL_MODE=source|release or --mode.
# Build a source checkout from a branch with WARREN_BRANCH=name or --branch name.
# Pin a specific release with WARREN_VERSION=v1.2.3 or --version v1.2.3.
#
# Restrict the operation to a subset of components with WARREN_COMPONENTS or
# --components (comma-separated: cli,mcp,ui — default: all). Warren ships three
# binaries: cli=warren, mcp=warren-mcp, ui=warren-ui.

set -euo pipefail

BIN_DIR="${HOME}/.local/bin"
RELEASE_BASE_URL="https://github.com/Rfluid/warren/releases"

OS="$(uname -s)"
ARCH="$(uname -m)"

# Detect Git Bash / MSYS / Cygwin under Windows and redirect users to the
# PowerShell installer — the ~/.local/bin convention is Unix-only.
case "$OS" in
    MINGW*|MSYS*|CYGWIN*)
        cat >&2 <<'EOF'
error: this script is for Linux/macOS only.

Run the PowerShell installer instead (from PowerShell, not Git Bash):
    powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
EOF
        exit 1
        ;;
esac

# Resolve script directory when invoked from a file; tolerate `curl | bash`,
# where BASH_SOURCE is empty / not a real file path.
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
else
    ROOT=""
fi

INSTALL_MODE="${WARREN_INSTALL_MODE:-}"
WARREN_BRANCH="${WARREN_BRANCH:-}"
WARREN_VERSION="${WARREN_VERSION:-}"
WARREN_COMPONENTS="${WARREN_COMPONENTS:-}"

ALL_COMPONENTS="cli mcp ui"

usage() {
    cat <<'EOF'
Usage: install.sh [options]

Options:
  --mode source|release   Override install mode detection.
  --branch <name>         In source mode, switch to and update this git branch.
  --version <tag>         In release mode, install this release tag (e.g. v1.2.3).
  --components <list>      Comma-separated subset to install: cli,mcp,ui
                          (cli=warren, mcp=warren-mcp, ui=warren-ui). Default: all.
  -h, --help              Show this help.

Environment equivalents:
  WARREN_INSTALL_MODE=source|release
  WARREN_BRANCH=<name>
  WARREN_VERSION=v1.2.3
  WARREN_COMPONENTS=cli,ui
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
        --mode)
            [ "$#" -ge 2 ] || { echo "error: --mode requires a value" >&2; exit 1; }
            INSTALL_MODE="$2"
            shift 2
            ;;
        --branch)
            [ "$#" -ge 2 ] || { echo "error: --branch requires a value" >&2; exit 1; }
            WARREN_BRANCH="$2"
            shift 2
            ;;
        --version|-v)
            [ "$#" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 1; }
            WARREN_VERSION="$2"
            shift 2
            ;;
        --components|-c)
            [ "$#" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 1; }
            WARREN_COMPONENTS="$2"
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

case "$INSTALL_MODE" in
    ""|source|release) ;;
    *)
        echo "error: --mode must be 'source' or 'release'" >&2
        exit 1
        ;;
esac

if [ -n "$WARREN_COMPONENTS" ]; then
    COMPONENTS="$(normalize_components "$WARREN_COMPONENTS")"
    [ -n "$COMPONENTS" ] || { echo "error: --components selected no components" >&2; exit 1; }
else
    COMPONENTS="$ALL_COMPONENTS"
fi

# Return 0 if component "$1" is in the selected set.
want_component() {
    case " $COMPONENTS " in *" $1 "*) return 0 ;; *) return 1 ;; esac
}

if [ -z "$INSTALL_MODE" ]; then
    if [ -n "$WARREN_BRANCH" ] && [ -n "$WARREN_VERSION" ]; then
        echo "error: --branch is for source installs and --version is for release installs; pass --mode to disambiguate" >&2
        exit 1
    elif [ -n "$WARREN_BRANCH" ]; then
        INSTALL_MODE="source"
    elif [ -n "$WARREN_VERSION" ]; then
        INSTALL_MODE="release"
    fi
fi

if [ "$INSTALL_MODE" = "release" ] && [ -n "$WARREN_BRANCH" ]; then
    echo "error: --branch is only supported with --mode source" >&2
    exit 1
fi

if [ "$INSTALL_MODE" = "source" ] && [ -n "$WARREN_VERSION" ]; then
    echo "error: --version is only supported with --mode release" >&2
    exit 1
fi

if [ -z "$INSTALL_MODE" ]; then
    if [ -n "$ROOT" ] && [ -f "$ROOT/Cargo.toml" ] && command -v cargo >/dev/null 2>&1; then
        INSTALL_MODE="source"
    else
        INSTALL_MODE="release"
    fi
fi

# ── Helpers ───────────────────────────────────────────────────────────────────

asset_name_for_host() {
    local version="$1"
    case "$OS-$ARCH" in
        Linux-x86_64)  printf 'warren-%s-x86_64-unknown-linux-gnu\n'  "$version" ;;
        Linux-aarch64) printf 'warren-%s-aarch64-unknown-linux-gnu\n' "$version" ;;
        Darwin-x86_64) printf 'warren-%s-x86_64-apple-darwin\n'        "$version" ;;
        Darwin-arm64)  printf 'warren-%s-aarch64-apple-darwin\n'       "$version" ;;
        *) return 1 ;;
    esac
}

resolve_latest_version() {
    curl -fsSLI -o /dev/null -w '%{url_effective}' \
        "${RELEASE_BASE_URL}/latest" | sed 's:.*/::'
}

verify_checksum() {
    local asset="$1"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c "${asset}.sha256"
    else
        shasum -a 256 -c "${asset}.sha256"
    fi
}

prepare_source_branch() {
    [ -n "$WARREN_BRANCH" ] || return 0
    [ -n "$ROOT" ] && [ -d "$ROOT/.git" ] || {
        echo "error: --branch requires source mode from a git checkout" >&2
        exit 1
    }
    command -v git >/dev/null 2>&1 || {
        echo "error: git not found — required by --branch" >&2
        exit 1
    }

    echo "▸ Switching source checkout to ${WARREN_BRANCH}…"
    git -C "$ROOT" fetch --prune origin "$WARREN_BRANCH" >/dev/null 2>&1 || true
    if git -C "$ROOT" rev-parse --verify --quiet "$WARREN_BRANCH" >/dev/null; then
        git -C "$ROOT" switch "$WARREN_BRANCH"
    elif git -C "$ROOT" rev-parse --verify --quiet "origin/$WARREN_BRANCH" >/dev/null; then
        git -C "$ROOT" switch --track "origin/$WARREN_BRANCH"
    else
        echo "error: branch '$WARREN_BRANCH' was not found locally or on origin" >&2
        exit 1
    fi

    if git -C "$ROOT" rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' >/dev/null 2>&1; then
        git -C "$ROOT" pull --ff-only
    fi
}

# ── Stage the binary ──────────────────────────────────────────────────────────
#
# After this block STAGING_DIR holds the `warren` binary.

if [ "$INSTALL_MODE" = "source" ]; then
    command -v cargo >/dev/null 2>&1 || {
        echo "error: cargo not found. Install Rust from https://rustup.rs" >&2
        exit 1
    }

    prepare_source_branch

    BUILD_PKGS=()
    want_component cli && BUILD_PKGS+=(-p warren-cli)
    want_component mcp && BUILD_PKGS+=(-p warren-mcp)
    want_component ui  && BUILD_PKGS+=(-p warren-ui)

    echo "▸ Building warren (release): ${COMPONENTS// /, }…"
    (cd "$ROOT" && cargo build --release "${BUILD_PKGS[@]}")

    STAGING_DIR="$ROOT/target/release"
else
    command -v curl >/dev/null 2>&1 || {
        echo "error: curl not found — required to download release artifacts" >&2
        exit 1
    }
    command -v tar >/dev/null 2>&1 || {
        echo "error: tar not found" >&2
        exit 1
    }

    if [ -z "$WARREN_VERSION" ]; then
        echo "▸ Resolving latest release…"
        WARREN_VERSION="$(resolve_latest_version)"
        [ -n "$WARREN_VERSION" ] || {
            echo "error: failed to determine the latest GitHub release version" >&2
            exit 1
        }
    fi

    ASSET="$(asset_name_for_host "$WARREN_VERSION")" || {
        echo "error: no published release artifact for ${OS}-${ARCH}" >&2
        exit 1
    }

    echo "▸ Installing ${WARREN_VERSION} (${ASSET})"

    DL_DIR="$(mktemp -d)"
    trap 'rm -rf "$DL_DIR"' EXIT

    (
        cd "$DL_DIR"
        curl -fsSL -O "${RELEASE_BASE_URL}/download/${WARREN_VERSION}/${ASSET}.tar.gz"
        curl -fsSL -O "${RELEASE_BASE_URL}/download/${WARREN_VERSION}/${ASSET}.sha256"
        verify_checksum "$ASSET"
        tar -xzf "${ASSET}.tar.gz"
    )

    STAGING_DIR="$DL_DIR/$ASSET"
fi

# ── Install the binary ──────────────────────────────────────────────────────────

mkdir -p "$BIN_DIR"

# Map each selected component to its binary and install it. cli=warren is the
# core binary (error if it's selected but missing); mcp=warren-mcp (per-workspace
# MCP bridge for the agent) and ui=warren-ui (GPUI desktop app) are guarded so a
# selection that an older archive predates is skipped rather than fatal.
for comp in $COMPONENTS; do
    case "$comp" in
        cli) bin="warren" ;;
        mcp) bin="warren-mcp" ;;
        ui)  bin="warren-ui" ;;
    esac
    if [ -f "$STAGING_DIR/$bin" ]; then
        install -m 755 "$STAGING_DIR/$bin" "$BIN_DIR/$bin"
        echo "▸ Installed $bin to $BIN_DIR"
    elif [ "$comp" = "cli" ]; then
        echo "error: $bin not found in $STAGING_DIR" >&2
        exit 1
    else
        echo "note: $bin not found in $STAGING_DIR — skipping" >&2
    fi
done

# ── Desktop entry ───────────────────────────────────────────────────────────
#
# The PATH binaries alone do not appear in a launcher / app search. On Linux we
# write a freedesktop .desktop entry + hicolor icons so warren-ui shows up in
# the applications menu. (The .deb / .AppImage bundles do this too; this covers
# install.sh / `just update`.) macOS Spotlight/Launchpad needs a real .app
# bundle — use the .dmg (`just package`) there.

register_desktop_entry_linux() {
    local data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
    local apps_dir="$data_home/applications"
    local icons_base="$data_home/icons/hicolor"
    local icon_src=""

    # Icons ship in the repo (source build) and in release archives (icons/).
    if [ -n "$ROOT" ] && [ -d "$ROOT/crates/warren-ui/assets/icons" ]; then
        icon_src="$ROOT/crates/warren-ui/assets/icons"
    elif [ -d "$STAGING_DIR/icons" ]; then
        icon_src="$STAGING_DIR/icons"
    fi

    mkdir -p "$apps_dir"
    if [ -n "$icon_src" ]; then
        for sz in 256 512 1024; do
            if [ -f "$icon_src/icon-$sz.png" ]; then
                mkdir -p "$icons_base/${sz}x${sz}/apps"
                install -m 644 "$icon_src/icon-$sz.png" "$icons_base/${sz}x${sz}/apps/warren.png"
            fi
        done
    fi

    cat > "$apps_dir/warren.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Warren
Comment=Local-first agent orchestrator with human-in-the-loop approval gates.
Exec=$BIN_DIR/warren-ui
Icon=warren
Terminal=false
Categories=Development;
EOF

    command -v update-desktop-database >/dev/null 2>&1 \
        && update-desktop-database "$apps_dir" >/dev/null 2>&1 || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 \
        && gtk-update-icon-cache -f -t "$icons_base" >/dev/null 2>&1 || true
    echo "▸ Registered Warren desktop entry ($apps_dir/warren.desktop)"
}

if want_component ui && [ -f "$BIN_DIR/warren-ui" ]; then
    case "$OS" in
        Linux)  register_desktop_entry_linux ;;
        Darwin) echo "note: for a Launchpad/Spotlight app on macOS, install the .dmg bundle (just package)." ;;
    esac
fi

# ── PATH check ────────────────────────────────────────────────────────────────

case ":$PATH:" in
    *":$BIN_DIR:"*)
        ;;
    *)
        echo ""
        echo "note: $BIN_DIR is not on your PATH. Add to your shell rc:"
        echo "    export PATH=\"\$HOME/.local/bin:\$PATH\""
        ;;
esac

echo ""
echo "✔ Warren installed."
echo ""
echo "Next steps:"
printf '\n  → %s\n' "Verify: warren --version"
printf '\n  → %s\n' "Register a workspace: warren workspace add <id> <path>"
printf '\n  → %s\n' "Drive the scheduler: warren tick <workspace> (wire it to cron / a systemd-timer you own for unattended runs)."
printf '\n  → %s\n' "Launch the desktop app: warren-ui (GPUI). The agent MCP bridge is warren-mcp."
printf '\n  → %s\n' "Docs: https://github.com/Rfluid/warren — see docs/product/user-flows.md and AGENTS.md."
