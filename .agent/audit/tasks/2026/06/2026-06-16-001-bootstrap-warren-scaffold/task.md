---
id: 2026-06-16-001-bootstrap-warren-scaffold
title: bootstrap warren scaffold
status: done
agent: claude-opus-4-8
started: 2026-06-16T21:30:42Z
ended: 2026-06-16T21:45:00Z
inputs: []
outputs:
  - Cargo.toml + 4 crate skeletons
  - docs/ (vision, architecture, data-model, roadmap, open-questions, README)
  - .agent/context/ populated
followups:
  - Step 0 spike — verify multi-subscription Claude auth (docs/open-questions.md Q1)
tags: [scaffold, bootstrap]
---

# Task: bootstrap warren scaffold

## Request
Scaffold a new project `./warren/` — a local-first orchestrator running Claude
Code agents against chosen comms (WhatsApp/Discord/Jira) and repos with
human-in-the-loop approval. Rust orchestration, GPUI UI, git-as-DB, several
isolated workspaces, docker-composed integrations. Install the same agentic
framework used in Astervia/wacraft, add docs/, register enough to resume a
fresh session.

## Context loaded
- Astervia/wacraft AGENTS.md, framework/ (install.sh, templates), .agent/context
