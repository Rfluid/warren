#!/usr/bin/env bash
# Warren uninstall script — Linux + macOS.
#
# Mirrors the `just uninstall` recipe so the README can curl this file
# directly (`curl -fsSL .../uninstall.sh | bash`) without requiring the
# user to have `just` / `cargo` / a cloned checkout.
#
# Removes the `warren` binary from ~/.local/bin. Warren installs no
# autostart units, desktop entries, or tray integration, so there is
# nothing else on the system to tear down.
#
# Workspace data lives inside each registered workspace and under
# WARREN_HOME (~/.local/share/warren by default) — both are preserved by
# design; remove them by hand if you want a clean slate.

set -euo pipefail

case "$(uname -s)" in
    Linux|Darwin)
        # Stop any running scheduler/agent/UI process, then remove the binaries.
        pkill -x warren 2>/dev/null || true
        pkill -x warren-mcp 2>/dev/null || true
        pkill -x warren-ui 2>/dev/null || true
        rm -f ~/.local/bin/warren ~/.local/bin/warren-mcp ~/.local/bin/warren-ui
        # Remove the Linux desktop entry + icons written by install.sh.
        data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
        rm -f "$data_home/applications/warren.desktop"
        rm -f "$data_home"/icons/hicolor/*/apps/warren.png
        command -v update-desktop-database >/dev/null 2>&1 \
            && update-desktop-database "$data_home/applications" >/dev/null 2>&1 || true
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
        rm -f ~/.local/bin/warren ~/.local/bin/warren-mcp ~/.local/bin/warren-ui
        ;;
esac

echo "✔ Removed warren binaries (workspace data + WARREN_HOME preserved)"
