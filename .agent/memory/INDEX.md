---
title: Memory index
status: current
version: 0.1.0
last_updated: 2026-07-03
last_verified: 2026-07-03
source_refs: []
owner: "@rfluid"
tags: [memory, index]
---

# Memory index

## Facts
- [`warren-product-model`](facts/warren-product-model.md) — pinned product model: two-class trust, Task list, SQLite-durable-git-synced-as-text, agent-agnostic, cloud-split structural.
- [`systemd-rtc-wake-needs-root`](facts/systemd-rtc-wake-needs-root.md) — `WakeSystem=true` needs a root system timer (user timers can't wake); RTC wakes from suspend only, never power-off; logged-out ticks = `loginctl enable-linger`.
- [`feed-brief-third-output-class`](facts/feed-brief-third-output-class.md) — agent output is exactly 3 classes: Task (do) / Approval (send, always-gate) / Brief (read, the Feed, never-gated); classify any new capability before building, mirror Task plumbing 1:1.
- [`docker-supervisor-is-integration-only`](facts/docker-supervisor-is-integration-only.md) — `docker.rs` is internal plumbing driven only by `integration.rs` (keyed by id); the raw `warren docker <compose-path>` CLI/UI/engine surface was removed. Never re-add a raw-path docker command; "sidecar" is retired for "bridge integration".
- [`cron-ux-builder-no-external-lib`](facts/cron-ux-builder-no-external-lib.md) — schedule cron UX is an in-app `CronBuilder` (modes→`to_cron`/`describe`) + next-runs preview via `scheduler::upcoming_labels` (the existing `cron` crate); deliberately no external cron-helper lib. Reuse it for any future schedule editing.

## Patterns
- [`architecture-invariants`](patterns/architecture-invariants.md) — the non-negotiable invariants (sensors never act, two-class approval gate, SQLite-durable-git-synced, no secrets in git, workspace isolation; + comms-only-via-proxy, setup-change-adds-doctor-check — conventions 6/7).
- [`warren-mcp-proxy-gate`](patterns/warren-mcp-proxy-gate.md) — sensors/actuators are upstream MCP servers fronted by `warren-mcp proxy`; reads pass through scoped, act tools → `mcp:<server>.<tool>` approvals; core re-spawns upstream on approve. `SensorKind` deprecated. (Q3 resolved.)
- [`doctor-extensibility`](patterns/doctor-extensibility.md) — `warren doctor` checks a workspace; deterministic fix vs copyable agent-prompt; every setup change adds a check (conventions 7).
- [`integration-contract`](patterns/integration-contract.md) — integrations declared in `integration.toml` (single source of truth → derives `.mcp.json`); `warren integration up/status`; two-layer health (docker ps + hand-rolled localhost `/health` GET, `ready` not just up); probe lazily in UI.
- [`zed-style-copy-block`](patterns/zed-style-copy-block.md) — reusable selectable monospace block + copy button (GPUI) for agent prompts / launch commands; generalize the `render_agent_box` clipboard pattern.
- [`ui-hands-off-to-user-terminal`](patterns/ui-hands-off-to-user-terminal.md) — F6 "Talk to warren" reveals folder + copies launch command; user runs the interactive session. Headless `-p` stays in CLI/scheduler. No portable terminal launcher on Linux.
- [`destructive-op-mcp-parity`](patterns/destructive-op-mcp-parity.md) — internal destructive ops (task_delete, schedule_remove, doctor_fix) DO go on MCP; even queue_edit (revise a pending request) is MCP-safe since it stays pending; only outward acts / gate-bypass (approve/reject) are barred from the agent (invariant 2).
- [`gpui-multiline-textinput`](patterns/gpui-multiline-textinput.md) — mimic Zed's AutoHeight soft-wrap prompt editor on the custom gpui `TextInput` (`multiline` mode); the `editor` crate isn't portable, but `shape_text` + `WrappedLineLayout` + `with_content_mask` are enough.
- [`gpui-selectable-readonly-text`](patterns/gpui-selectable-readonly-text.md) — read-only selectable/copyable text without an input: wrap `StyledText` (dodges the request_layout height problem) + selection in `with_element_state`; `sel`/`sel_muted`/`sel_faint`, funnel grep-enforced.
- [`gpui-inflight-button-spinner`](patterns/gpui-inflight-button-spinner.md) — button "working…" feedback: in-flight flag/map → `cx.notify()` → spawn with a ~400ms timer floor → run → clear → notify; `spinner()` on the active control, dim the rest. `start_refresh` (bool) + `start_integration_op`/`int_button` (per-id map).
- [`sqlite-dynamic-in-clause`](patterns/sqlite-dynamic-in-clause.md) — multi-value filters take `&[T]` (empty = all) + dynamic `IN (?, …)` via `params_from_iter`; "All = empty collection" unifies UI multi-select / CLI repeatable flag / MCP array. Bind query_map to a local (E0597).
- [`markdown-diagram-cli-renderers`](patterns/markdown-diagram-cli-renderers.md) — GPUI markdown Mermaid renders in-process; DOT/PlantUML/Vega-Lite render through local SVG CLIs (`dot`, `plantuml`, `vl2svg`) and fall back to source with install hints when missing.
- [`warren-context-menu-gap`](patterns/warren-context-menu-gap.md) — Warren has direct right-click event handling but no reusable Zed-style `ContextMenu` primitive yet; build that before promising visible right-click menu entries like `Copy Link`.
- [`small-focused-modules`](patterns/small-focused-modules.md) — no giant `.rs` files: split anything approaching ~1000 lines into a `foo/` module dir grouped by concern, ~600-line target, tests always in a sibling file, re-export from the root so call sites don't move.

## Lessons
- [`sqlite-sys-pin-stable-rust`](lessons/sqlite-sys-pin-stable-rust.md) — pin `libsqlite3-sys =0.35` / `rusqlite 0.37`; newer sys uses unstable `cfg_select!` and won't build on stable rustc.
- [`gpui-from-cratesio`](lessons/gpui-from-cratesio.md) — use `gpui = "0.2.2"` from crates.io (self-contained, edition 2024), not a Zed git rev (huge clone + `[patch]` breakage).
- [`git-text-state-migration-burden`](lessons/git-text-state-migration-burden.md) — durable state is git-text; a data-model change needs migration in BOTH `migrate_*` (working DB, rebuild table) AND `import_text` (read old JSON raw, convert); SQLite can't drop/NOT-NULL a column in place.
- [`gpui-markdown-mermaid-svg`](lessons/gpui-markdown-mermaid-svg.md) — for MIT-compatible markdown Mermaid previews, generate SVG with a compatible renderer and feed it to GPUI via `Image::from_bytes(ImageFormat::Svg, ...)`; do not copy Zed's GPL `mermaid_render` crate.
- [`pulldown-tight-list-inline-events`](lessons/pulldown-tight-list-inline-events.md) — `pulldown-cmark` tight list items can emit inline events directly under `Start(Item)` without `Start(Paragraph)`; loose inline parsing must handle links/emphasis/code-like inline structure.
