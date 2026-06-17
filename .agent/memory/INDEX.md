---
title: Memory index
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs: []
owner: "@rfluid"
tags: [memory, index]
---

# Memory index

## Facts
- [`warren-product-model`](facts/warren-product-model.md) — pinned product model: two-class trust, Task list, SQLite-durable-git-synced-as-text, agent-agnostic, cloud-split structural.

## Patterns
- [`architecture-invariants`](patterns/architecture-invariants.md) — the five non-negotiable invariants (sensors never act, two-class approval gate, SQLite-durable-git-synced, no secrets in git, workspace isolation).

## Lessons
- [`sqlite-sys-pin-stable-rust`](lessons/sqlite-sys-pin-stable-rust.md) — pin `libsqlite3-sys =0.35` / `rusqlite 0.37`; newer sys uses unstable `cfg_select!` and won't build on stable rustc.
- [`gpui-from-cratesio`](lessons/gpui-from-cratesio.md) — use `gpui = "0.2.2"` from crates.io (self-contained, edition 2024), not a Zed git rev (huge clone + `[patch]` breakage).
