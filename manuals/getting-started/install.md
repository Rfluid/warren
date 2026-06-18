---
title: Install Warren
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: install.sh
  - path: justfile
owner: "@rfluid"
tags: [manuals, getting-started, install]
---

# Install Warren

Warren is a CLI-driven local orchestrator. The installer just drops the `warren`
binary on your `PATH` — there is no daemon and no autostart. The scheduler runs
only when you invoke `warren tick` (manually, or from a cron / systemd-timer you
own — see [../cli/run-and-tick.md](../cli/run-and-tick.md)).

## Linux / macOS

### From a release (no toolchain needed)

```bash
curl -fsSL https://raw.githubusercontent.com/Rfluid/warren/main/install.sh | bash
```

Downloads the latest release for your host, verifies its checksum, installs to
`~/.local/bin/warren`. Pin a version with `--version v1.2.3` (or
`WARREN_VERSION=v1.2.3`).

### From source (a clone)

```bash
git clone https://github.com/Rfluid/warren && cd warren
./install.sh                 # builds with cargo, installs to ~/.local/bin
```

`install.sh` auto-detects mode: a clone with `cargo` present → source build,
otherwise → release download. Force it with `--mode source|release`. Build from
a branch with `--branch <name>` (source mode only). Needs Rust — get it from
<https://rustup.rs>.

### Windows

The bash installer is Unix-only. From **PowerShell** (not Git Bash):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

## PATH

If the installer warns that `~/.local/bin` isn't on your `PATH`, add to your
shell rc:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Source builds install **two** binaries: `warren` (the CLI) and `warren-mcp` (the
per-workspace MCP server the agent uses — see [../mcp.md](../mcp.md)). Both land
in `~/.local/bin`. Release archives may not bundle `warren-mcp` yet; the
installer adds it when present.

## Verify

```bash
warren --version
warren workspace list      # "no workspaces — add one with `warren workspace add`"
command -v warren-mcp      # MCP server is on PATH (it speaks stdio, no --help)
```

## Running without installing (development)

From a clone, the [`justfile`](../../justfile) wraps `cargo`:

```bash
just run workspace list     # = cargo run -p warren-cli -- workspace list
just dev workspace list     # same, against a throwaway sandbox home (.dev/warren-home)
just ui                     # launch the desktop UI
just ui-text                # the text-dashboard fallback
just demo                   # end-to-end walkthrough in a temp sandbox
```

Throughout the manuals commands are written as `warren …`; if you're running
from a clone, prefix with `just run` (or `cargo run -p warren-cli --`).

## Where Warren keeps things

- **Machine registry** — `$WARREN_HOME/registry.json` (default `~/.warren/`).
  Lists workspaces and agents. Override per-command with `warren --home <dir>`.
- **Per-workspace state** — inside each workspace folder (`state/*.json` is
  git-synced; `.warren/` is the rebuildable working DB + recall index,
  gitignored).

## Uninstall

```bash
./uninstall.sh              # removes ~/.local/bin/warren
```
