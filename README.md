<h1 align="center">Warren</h1>

<p align="center">
  <img src="crates/warren-ui/assets/icons/icon-256.png" alt="Warren" width="96" height="96"/>
</p>

<p align="center">
  <strong>Local-first agent orchestrator with human-in-the-loop approval gates</strong><br/>
  <em>Put Claude Code agents everywhere work happens — and stay in the loop on anything that acts outward.</em>
</p>

<hr/>

Warren is a Rust **orchestrator** that runs Claude Code agents against your
chosen communications (WhatsApp / Discord / Jira) and repos. Agents
periodically **observe** what's bound to a workspace and **propose** work; you
approve anything that reaches the outside world. Outward sends always pass a
human edit-and-approve gate — Warren drafts, you fix the exact wording, you
approve, then it goes on the wire. A **GPUI desktop UI** and a scriptable
`warren` CLI surface the approval queue, tasks, schedules, and bridge health;
the agent itself reaches Warren — and only Warren — through a scoped MCP server.

## Contents

- [Screenshots](#screenshots)
- [Why Warren?](#why-warren)
- [Features](#features)
- [The safety model](#the-safety-model)
- [CLI](#cli)
- [Configuration](#configuration)
- [Installation](#installation)
    - [System dependencies (Linux)](#system-dependencies-linux)
    - [System dependencies (macOS)](#system-dependencies-macos)
    - [System dependencies (Windows)](#system-dependencies-windows)
    - [Install from GitHub Releases](#install-from-github-releases)
    - [Build from source](#build-from-source)
    - [Running the scheduler](#running-the-scheduler)
    - [Native desktop installers](#native-desktop-installers)
    - [Common commands](#common-commands)
    - [Updating](#updating)
    - [Uninstall](#uninstall)
- [Compatibility](#compatibility)
- [Under the hood](#under-the-hood)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

## Screenshots

<!--
Add real screenshots to assets/screenshots/. The captions below double as
shot guidance — capture exactly what each one describes. Filenames are
referenced from the <img> src so you can drop PNGs in without touching
the README.
-->

<p align="center">
  <img src="assets/screenshots/ui-approvals.png"
       alt="Warren desktop UI on the Approvals pane: a pending whatsapp.send request with an editable draft text box, a reason line, and Approve / Reject buttons"
       width="640"/>
  <br/><em>Approvals pane — the gate. Edit the draft, then approve (sends) or reject.</em>
</p>

<p align="center">
  <img src="assets/screenshots/ui-workspaces.png"
       alt="Warren desktop UI showing the workspace switcher sidebar with work / personal entries and an inline add-workspace form, alongside the tabbed main area"
       width="640"/>
  <br/><em>Workspace switcher — each workspace is an isolated burrow; switching switches everything.</em>
</p>

<p align="center">
  <img src="assets/screenshots/ui-tasks.png"
       alt="Warren desktop UI on the Tasks pane listing proposed tasks with state controls and an auto/checkpoint trust toggle per task"
       width="640"/>
  <br/><em>Tasks pane — browse proposed work, set state, toggle per-task trust (auto ↔ checkpoint).</em>
</p>

<p align="center">
  <img src="assets/screenshots/ui-schedules.png"
       alt="Warren desktop UI on the Schedules pane showing recurring agent workflows with add / remove / pause / run-now controls"
       width="640"/>
  <br/><em>Schedules pane — recurring agent work; each schedule runs a named workflow.</em>
</p>

<p align="center">
  <img src="assets/screenshots/ui-doctor.png"
       alt="Warren desktop UI on the Doctor pane: one row per workspace health check, a Fix button for deterministic problems, and a copyable agent prompt for the rest"
       width="640"/>
  <br/><em>Doctor pane — workspace health with one-click fixes and copy-to-agent prompts.</em>
</p>

<p align="center">
  <img src="assets/screenshots/cli-queue.png"
       alt="A terminal showing warren queue list and warren queue approve, with the approved message appended to state/outbox.jsonl"
       width="640"/>
  <br/><em>Same engine from the CLI — every UI action maps 1:1 to a <code>warren</code> command.</em>
</p>

## Why Warren?

AI agents are most useful where your work already happens — your chats, your
issue tracker, your repos. But handing an agent the keys to *send* on your
behalf is the part that keeps you up at night. Warren's answer is a hard
separation: agents can **observe** and **propose** freely, but **acting
outward always stops at a human gate**. You get agents embedded in your
comms and code without ever giving up control of what leaves your machine —
and it all runs locally, synced over plain git.

## Features

- **Human-in-the-loop gate** — every side effect the agent wants becomes an `ApprovalRequest`. Outward comms always require you to edit the draft and approve; internal work runs auto by default, toggled to require-approval per task.
- **Two-class trust (a safety invariant, not a default)** — outward send can *never* be relaxed to silent send; it is enforced in the core and covered by tests.
- **Multiple isolated workspaces** — split work / personal / projects. Each has its own config, permitted sensors, approval policy, **own Claude subscription**, and git remote.
- **Sensors & actuators via an MCP proxy** — comms aren't hand-written adapters; they're real upstream MCP servers (WhatsApp / Discord / Jira) fronted by a Warren proxy. Read tools pass through within scope; act tools become approvals.
- **Scheduler + agent runner** — cron-like, per-workspace schedules run Claude Code headless on a tick; `warren tick` fires what's due (wire it to a systemd timer for unattended runs).
- **Git is the sync transport** — durable state lives in SQLite and is committed **as text** so it diffs, merges, and syncs across devices; the `.db` is rebuilt on pull. Commit / push / pull with conflict surfacing.
- **Three surfaces, one engine** — a scriptable `warren` CLI, a GPUI desktop app, and the agent's own scoped MCP tool surface. The UI is a thin client; all state and policy live in `warren-core`.
- **Workspace doctor** — health checks with deterministic fixes or a copyable agent prompt to self-heal, across CLI / UI / MCP.
- **Local-first, cloud-ready** — a hard API boundary between core and every surface keeps tasks, schedules, and sensors location-agnostic for a later cloud split. V1 is all-local.

## The safety model

Three concerns are kept deliberately apart — mushing them together is the usual
mistake, and keeping them split is what makes the guarantees hold:

1. **Sensors** observe comms. **Pull-only. They never act.**
2. **Actuators** perform side effects (git commit, send a message, restart a compose). **Every call is gated by the approval queue.**
3. **Brain** — Claude agents that read sensor output and *propose* actuator calls.

Because sensors hold no act capability, a hallucinating or compromised brain
still cannot send anything that hasn't passed the human gate. The agent's
**only** interface is `warren-mcp`, which can read, manage tasks/schedules, and
*propose* — but has **no approve/reject**. An agent that could approve its own
outward send would collapse the gate, so only the human (via the UI or CLI) can
approve.

| Class | Examples | Default policy |
|---|---|---|
| **Outward comms** | `whatsapp.send`, `discord.send`, wrapped `mcp:<server>.<tool>` act tools | **Always `RequireHuman`** — draft → you edit → you approve → wire. Cannot be made silent. |
| **Internal work** | `git.commit`, `task.update`, `memory.write` | `Auto` by default; toggle to `RequireHuman` per task. |

Full design: [`docs/engineering/architecture.md`](docs/engineering/architecture.md)
and [`docs/engineering/mcp-proxy.md`](docs/engineering/mcp-proxy.md).

## CLI

`warren` with no arguments shows help; every command group runs headless so it
can be scripted. The CLI has full parity with the UI:

```bash
warren workspace add work ~/code/work --name "Work"    # register + scaffold a workspace
warren mcp add work whatsapp whatsapp-mcp              # front an upstream comms MCP via the proxy
warren task list work                                  # the task list
warren queue list work                                 # the approval queue (the gate)
warren queue approve work <id> --draft "edited text"   # edit + approve an outward send
warren schedule add work nightly dep-update --every-minutes 60   # run a workflow on a tick
warren tick work                                        # fire due schedules now
warren run work "triage #general and propose follow-ups"
warren doctor check work                                # workspace health + fixes
warren sync status work                                 # git commit / push / pull / status
```

List commands paginate (`--limit` / `--offset`). Pass `--home <dir>` to point at
an alternate Warren home (handy for trying things without touching `~/.warren`).
See the per-command manuals under [`manuals/cli/`](manuals/README.md#cli-reference-per-command-group)
and the [quickstart](manuals/getting-started/quickstart.md) for a 5-minute
end-to-end walkthrough.

## Configuration

Warren keeps a small **machine-local registry** plus **per-workspace state**.
There is no single global config file — a workspace *is* its folder.

| Location | What lives there |
|---|---|
| `$WARREN_HOME` (default `~/.warren`) | `registry.json` — the list of registered workspaces + agent backends. |
| `<workspace>/.warren/state.db` | SQLite durable store (rebuilt locally on git pull). |
| `<workspace>/state/*.json` | The store serialized **as text** so it diffs / merges / syncs over git. |
| `<workspace>/.mcp.json` | Wires the agent to `warren-mcp` (scoped to the workspace) + proxied upstream MCPs. |
| `<workspace>/.agent/`, `AGENT.md` / `AGENTS.md` / `CLAUDE.md` | The agent-agnostic workspace contract (same shape as this repo). |

Useful environment variables:

| Variable | Purpose |
|---|---|
| `WARREN_HOME` | Override the home dir (else `~/.warren`). Also settable per-command via `--home`. |
| `WARREN_WORKSPACE` | Selects the workspace for `warren-mcp` (set in `.mcp.json`). |
| `WARREN_AGENT_CMD` | Override the agent command the runner spawns (defaults to headless `claude -p`); handy for tests/demos. |

Each workspace resolves its **own** Claude credential/config dir, so distinct
subscriptions can run side by side on one machine.

## Installation

Warren is driven by the `warren` CLI, with an optional `warren-ui` GPUI desktop
app and the `warren-mcp` agent bridge. Unlike a tray app it installs **no
autostart wiring** — the installer just drops the binaries on `PATH`. The
scheduler runs when you invoke `warren tick` (manually, or from a systemd timer
/ cron you wire up — see [Running the scheduler](#running-the-scheduler)).

Grab a prebuilt release (next sections) or build from source with Cargo
(needs an edition-2024 toolchain — **Rust ≥ 1.85** — for the GPUI desktop build;
the CLI alone is happy on older stable).

### System dependencies (Linux)

The `warren` CLI and `warren-mcp` need no system packages. The `warren-ui`
GPUI desktop build links the X/XKB stack:

```bash
# Debian/Ubuntu
sudo apt install build-essential pkg-config \
                 libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev
```

The runtime libraries (`libxcb1`, `libxkbcommon0`, `libxkbcommon-x11-0`) are
also needed to launch a release `warren-ui` — the `-dev` packages above cover
them. No display / font stack (headless box, SSH, CI)? The CLI works as-is, and
`warren-ui --no-default-features` falls back to a text dashboard.

### System dependencies (macOS)

```bash
xcode-select --install                  # AppKit / linker
```

Release archives ship plain binaries; the `.dmg` bundle (`just package`) is
unsigned, so on first launch Gatekeeper will quarantine it. Either right-click
`Warren.app` → **Open** and confirm, or strip the flag:

```bash
xattr -dr com.apple.quarantine /Applications/Warren.app
```

### System dependencies (Windows)

No system packages required — the MSVC C runtime ships with Windows. To build
from source you'll need:

```powershell
# Install Rust (https://rustup.rs) and the MSVC build tools
# (Visual Studio "Desktop development with C++" workload or VS Build Tools).
rustup target add x86_64-pc-windows-msvc      # default on Windows hosts
```

Windows binaries are unsigned: SmartScreen may prompt on first run.

### Install from GitHub Releases

Published releases include per-host archives containing the `warren`,
`warren-mcp`, and `warren-ui` binaries (plus icons), and native desktop
installers (see [below](#native-desktop-installers)):

- Linux x86_64 (gnu) — `x86_64-unknown-linux-gnu`
- Linux aarch64 (gnu) — `aarch64-unknown-linux-gnu` _(experimental)_
- macOS Intel — `x86_64-apple-darwin`
- macOS Apple Silicon — `aarch64-apple-darwin`
- Windows x86_64 — `x86_64-pc-windows-msvc`
- Windows aarch64 — `aarch64-pc-windows-msvc` _(experimental)_

Run the installer — it auto-detects your host, downloads the matching archive,
verifies its checksum, and puts the binaries on `PATH`:

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/Rfluid/warren/main/install.sh | bash
```

```powershell
# Windows (PowerShell)
iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/install.ps1)
```

Pin a specific release with `--version v1.2.3` (or `WARREN_VERSION`). Make sure
`~/.local/bin` (Linux/macOS) or `%LOCALAPPDATA%\Programs\Warren` (Windows) is on
`PATH`. On Linux the installer also registers a `warren.desktop` entry + icons so
`warren-ui` shows up in your app launcher.

### Build from source

#### One-shot install

```bash
./install.sh        # auto-detects source mode in a checkout; builds + installs
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

Or, with [`just`](https://github.com/casey/just):

```bash
just install                 # build (release) + install to ~/.local/bin
```

```powershell
just install-windows         # same, for Windows
```

#### Manual

```bash
cargo build --release -p warren-cli -p warren-mcp -p warren-ui
install -Dm755 target/release/warren     ~/.local/bin/warren
install -Dm755 target/release/warren-mcp ~/.local/bin/warren-mcp
install -Dm755 target/release/warren-ui  ~/.local/bin/warren-ui   # optional desktop app
```

(Skip `-p warren-ui` if you only want the CLI + agent bridge and don't need the
GPUI desktop dependencies.)

### Running the scheduler

Warren has no daemon — schedules fire when `warren tick` runs. For unattended
runs, install the bundled **systemd user timer** (Linux):

```bash
warren timer install                 # fires `warren tick` every 60s
warren timer install --interval 300 --linger   # every 5 min, even while logged out
warren timer status                  # next fire time
warren timer uninstall
```

`warren tick` with no workspace ticks every registered workspace — that's what
the timer invokes. On macOS / Windows (or if you'd rather not use systemd), wire
`warren tick` into a launchd job, Scheduled Task, or plain cron.

### Native desktop installers

To get Warren registered as a real desktop app (Launchpad / app menu / Start
Menu), build the platform installers with
[`cargo-packager`](https://github.com/crabnebula-dev/cargo-packager):

```bash
cargo install cargo-packager --locked
just package                 # → dist-bundles/
```

| Platform | Output |
|---|---|
| Linux | `.deb` / `.AppImage` (writes a `.desktop` entry + hicolor icons) |
| macOS | `.app` / `.dmg` (Launchpad + `/Applications`) |
| Windows | NSIS `.exe` (Start Menu shortcut) |

Each bundle ships all three binaries; `warren-ui` is the launchable entry.

### Common commands

| Command | What it does |
|---|---|
| `just run <args>` | Run the `warren` CLI without installing (e.g. `just run workspace list`) |
| `just ui` / `just ui-text` | Launch the GPUI desktop app / the no-GPU text dashboard |
| `just tick <workspace>` | Run one scheduler tick |
| `just demo` | End-to-end walkthrough in a throwaway sandbox (gate, outbox, schedule, git) |
| `just ci` | Everything CI checks: format, lint (clippy `-D warnings`), test |
| `just update` / `just uninstall` | Reinstall in place / remove the installed binaries |

### Updating

`warren update` runs the uninstall + install scripts in place. Inside a source
checkout it rebuilds from source (like `just update`); anywhere else it fetches
the scripts from GitHub. Extra flags are forwarded to the installer:

```bash
warren update                       # in place
warren update --mode release --version v1.2.3
warren update --components cli,ui   # update only a subset of the binaries
```

Pass `--components cli,mcp,ui` (any subset, default all) to `install`/`uninstall`/
`update` to operate on just those binaries — `cli`=`warren`, `mcp`=`warren-mcp`,
`ui`=`warren-ui`.

The dependency-free path is **two curls / two `iex`s** — no `cargo`, no `just`,
no checkout required:

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/Rfluid/warren/main/uninstall.sh | bash
curl -fsSL https://raw.githubusercontent.com/Rfluid/warren/main/install.sh   | bash
```

```powershell
# Windows (PowerShell)
iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/uninstall.ps1)
iex (irm https://raw.githubusercontent.com/Rfluid/warren/main/scripts/install.ps1)
```

**Your workspace data and `WARREN_HOME` are preserved** through both halves.

### Uninstall

```bash
# Linux / macOS
just uninstall            # stops any running warren / warren-mcp / warren-ui,
                          # removes the binaries + the Linux desktop entry/icons
```

```powershell
# Windows (PowerShell)
just uninstall-windows    # removes the binaries from %LOCALAPPDATA%\Programs\Warren
```

Workspace data lives inside each registered workspace folder and under
`WARREN_HOME` (`~/.warren` by default) — **both are preserved by design**. Delete
them by hand if you want a clean slate.

## Compatibility

The `warren` CLI and `warren-mcp` run anywhere Rust does. The `warren-ui` GPUI
desktop app targets the GPU-backed platforms below; on a headless box use
`warren-ui --no-default-features` (text dashboard) or just the CLI.

| Platform | Target | CLI / MCP | GPUI desktop | Status |
|---|---|---|---|---|
| **Linux x86_64** | `x86_64-unknown-linux-gnu` | ✅ | ✅ (needs xcb / xkbcommon) | ✅ Released |
| Linux aarch64 | `aarch64-unknown-linux-gnu` | ✅ | ⚠️ | ⚠️ Experimental — cross-link may fail |
| **macOS Intel** | `x86_64-apple-darwin` | ✅ | ✅ | ✅ Released |
| **macOS Apple Silicon** | `aarch64-apple-darwin` | ✅ | ✅ | ✅ Released |
| **Windows x86_64** | `x86_64-pc-windows-msvc` | ✅ | ✅ | ✅ Released |
| Windows aarch64 | `aarch64-pc-windows-msvc` | ✅ | ⚠️ | ⚠️ Experimental |

Issues confirming or fixing any of the ⚠️ rows are welcome — see
[Under the hood](#under-the-hood) for the relevant code paths.

## Under the hood

A few decisions worth knowing about if you're contributing or debugging:

### The MCP proxy gate

Sensors and actuators are **not** hand-written adapters. They're real upstream
MCP servers reached **through a Warren proxy** — `warren-mcp` is the only MCP the
agent talks to. The proxy passes read/observe tools through (a **sensor** = a
server whose tools are all reads) and converts act tools into `ApprovalRequest`s
(an **actuator** = a server's gated `approval_tools`). On approve, the core
re-spawns the upstream MCP (`mcp_client`) and makes the real call with your
edited payload. This keeps Warren the source of truth for **scope** and the
**gate** for any MCP tool. Design:
[`docs/engineering/mcp-proxy.md`](docs/engineering/mcp-proxy.md).

### The gate is a tested invariant

`is_outward(...)` keeps every wrapped act tool gated, and `approval::decide`
refuses to set an outward send to `Auto` — that's a unit-tested safety
invariant, not a configurable default. Reject-with-feedback surfaces the reason
back to the agent so it can revise.

### Git as the sync transport

Durable state lives in per-workspace SQLite (`.warren/state.db`) and is
serialized to git-tracked text (`state/*.json`) on every commit, so history is
diffable and mergeable. `warren sync` does `commit` (export-text-first) /
`push` / `pull --rebase`; conflicts halt auto-pull and surface the path, and the
`.db` is rebuilt from text after pull. The only ephemeral piece is the memory
recall index. Design: [`docs/engineering/data-model.md`](docs/engineering/data-model.md).

### Published-crate GPUI build

`warren-ui` builds against `gpui = "0.2.2"` from crates.io — a self-contained
published crate, **no Zed monorepo clone** and no transitive git patches. It's
behind the default `desktop` feature; `--no-default-features` drops the GPU/font
stack for the text dashboard.

### Location-agnostic boundary

Core talks to surfaces and workers over an API boundary (no in-process
shortcuts), so tasks, schedules, and sensors can run local now and in the cloud
later. V1 is all-local. Component map:
[`docs/engineering/architecture.md`](docs/engineering/architecture.md).

### Multi-subscription note (known sharp edge)

Running distinct Claude subscriptions per workspace on one machine needs
isolated credential/config dirs (one per subscription). The credential-dir
wiring is in place; the exact auth mechanics against a live Claude subscription
are still being verified — see roadmap Step 0 and
[`docs/planning/open-questions.md`](docs/planning/open-questions.md).

## Roadmap

Shipped

- [x] **Workspace registry + local API** — machine-local registry, per-workspace SQLite serialized to git-tracked text; `warren workspace add|list|show|remove`
- [x] **Scheduler + agent runner** — cron-like schedules run Claude Code headless per workspace; `warren tick` / `warren run`
- [x] **Approval queue + first actuators** — the gate end to end (`git.commit`, `task.*`, `memory.write`, outward `*.send` → git-tracked outbox); outward sends can never be `Auto`
- [x] **GPUI desktop UI** — workspace switcher + tabbed panes (Approvals, Tasks, Workflows, Schedules, MCP servers, Doctor, Sync & Health); thin client over the engine
- [x] **MCP proxy gate + wrapped-server registry** — `McpServer` / `WrapPolicy`; `warren-mcp proxy <server>` fronts upstream comms MCPs; reads pass through scoped, act tools → approvals
- [x] **Approval-on-tool-call execution** — re-spawn the upstream MCP on approve and make the real call with the edited draft; reject-with-feedback to the agent
- [x] **Workspace doctor** — checks + deterministic fixes + copyable agent prompts across CLI / UI / MCP
- [x] **Feed** — read-only agent briefs (digests), a third agent-output class beside tasks and approvals; never gated

In progress

- [ ] **Docker supervisor + bridge compose** — up / down / restart / status is wired; the WhatsApp bridge compose + its upstream MCP is the remaining work
- [ ] **Multi-subscription auth spike** — verify isolated Claude credential dirs against a live subscription (roadmap Step 0)
- [ ] Remove the legacy `SensorKind` / `Sensor` enum path now that sensors are wrapped MCP servers

Later

- [ ] Jira via MCP; richer `WrapPolicy` scope enforcement; fine-grained per-conversation scope
- [ ] Per-repo scheduled maintenance
- [ ] Cross-workspace dashboards
- [ ] Cloud split of selected workers behind the existing API boundary

See [`docs/planning/roadmap.md`](docs/planning/roadmap.md) for the ordered build
steps and current status.

## Contributing

The repo uses a multi-agent framework with persistent memory, audit trails, and
tracked documentation. Start at [`AGENTS.md`](AGENTS.md) for the contributor
contract (task lifecycle, doc discipline, conventions), and
[`docs/README.md`](docs/README.md) for the design rationale. Before opening a PR,
run `just pre-pr` (format + clippy `-D warnings` + tests).

## License

MIT
