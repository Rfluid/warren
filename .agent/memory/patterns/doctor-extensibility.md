---
id: doctor-extensibility
type: pattern
title: Every workspace-setup change adds a doctor check
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
discovered: 2026-06-18
source_task: 2026-06-19-001-mcp-oriented-sensor-architecture-warren-proxy-gate-workspace-doctor-design-docs
source_refs:
  - path: docs/engineering/doctor.md
  - path: .agent/context/conventions.md
owner: "@rfluid"
confidence: high
tags: [doctor, conventions, design]
supersedes: ~
---

# Every workspace-setup change adds a doctor check

## What
`warren doctor` answers "is this a well-formed warren workspace?" via a list of
`DoctorCheck { id, title, severity, status, detail, fix }`. `fix` is `None`,
`Deterministic` (engine.doctor_fix rewrites the file), or `AgentPrompt(String)` (a
ready prompt the user copies to the workspace agent, which runs `doctor_fix` over MCP).
Conventions invariant 7: **any change that adds/alters workspace setup MUST add or
update a check.**

## Why it matters
Setup keeps growing (MCP proxy entries, wrapped servers, credentials, entrypoints, sync
wiring). A setup feature with no check is an unobservable failure mode — e.g. a missing
proxy entry silently bypasses the gate. Doctor is only useful if it stays exhaustive.

## How to apply
Shipping a setup-touching change? Add a `DoctorCheck` with a stable `id`; prefer a
`Deterministic` fix (one-click) when the remedy is unambiguous, else an `AgentPrompt`.
Expose doctor across all three surfaces (CLI `warren doctor`, MCP `doctor_check`/
`doctor_fix` — internal, allowed per [[destructive-op-mcp-parity]], UI Doctor tab). The
agent-prompt block renders with the reusable copy component — see [[zed-style-copy-block]].
Reviewers reject setup changes lacking a check.
