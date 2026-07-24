---
id: sqlite-sys-pin-stable-rust
type: lesson
title: Pin libsqlite3-sys ≤0.35 (rusqlite 0.37) to build on stable rustc
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
discovered: 2026-06-17
source_task: 2026-06-17-002-implement-warren-core-engine-cli
source_refs:
  - path: crates/warren-core/Cargo.toml
owner: "@rfluid"
confidence: high
tags: [rust, dependencies, build, sqlite]
---

# Pin libsqlite3-sys ≤0.35 (rusqlite 0.37) to build on stable rustc

## What
`rusqlite 0.40` pulls `libsqlite3-sys 0.38.1`, whose `build.rs` uses the
**unstable `cfg_select!` macro** (rust-lang #115585). On stable rustc (1.94 here)
the build fails with `error[E0658]: use of unstable library feature cfg_select`.
Fix: `rusqlite = "0.37"` + a direct pin `libsqlite3-sys = "=0.35.0"` in
`crates/warren-core/Cargo.toml` (rusqlite 0.37 requires sys `^0.35`).

## Why it matters
The failure is in a transitive C-binding build script, so the error points at
`~/.cargo/registry/.../libsqlite3-sys-0.38.1/build.rs`, not at our code — easy to
misread as a toolchain problem. Bumping `rusqlite` to "latest" will silently
reintroduce it until rustc stabilises `cfg_select` or the sys crate stops using it.

## How to apply
When adding/upgrading any SQLite (or other native-`-sys`) dependency, check it
builds on the project's stable toolchain before committing the bump. If a `-sys`
crate fails on an unstable feature, pin the highest version that predates it
rather than switching toolchains to nightly. Re-evaluate once `cfg_select`
stabilises. Related: the store lives in `crates/warren-core/src/store.rs`.
