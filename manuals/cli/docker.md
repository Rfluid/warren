---
title: "CLI: warren docker"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-cli/src/main.rs
  - path: crates/warren-core/src/docker.rs
owner: "@rfluid"
tags: [manuals, cli, docker]
---

# `warren docker`

Supervise sidecar docker composes — the unofficial-API integrations Warren
brings up and can kill/relaunch (flow F2 / roadmap Step 6). The canonical case
is the WhatsApp bridge. Each subcommand takes a path to a `docker-compose.yml`.

## Subcommands

```bash
warren docker up      ./integrations/whatsapp/docker-compose.yml
warren docker status  ./integrations/whatsapp/docker-compose.yml
warren docker restart ./integrations/whatsapp/docker-compose.yml
warren docker down    ./integrations/whatsapp/docker-compose.yml
```

| Command | Action |
|---|---|
| `up` | Bring the compose up. |
| `down` | Tear it down. |
| `restart` | Down + up (recover a wedged bridge). |
| `status` | Print the compose's container status. |

## Requirements

- A working `docker` (with the `compose` plugin) on `PATH`.
- The compose file is yours to supply; Warren only supervises lifecycle.

## Status

The supervisor (`up`/`down`/`restart`/`status`) is wired. The actual WhatsApp
bridge compose + its sensor/`whatsapp.send` adapter are the remaining Step 6
work (see [`docs/planning/roadmap.md`](../../docs/planning/roadmap.md)). Whatever
the bridge exposes, the `whatsapp.send` actuator stays **always-gated** outward.

End-to-end intent: [../guides/docker-bridge.md](../guides/docker-bridge.md).
