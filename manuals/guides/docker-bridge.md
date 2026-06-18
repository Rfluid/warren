---
title: "Guide: the docker bridge"
status: current
version: 0.1.0
last_updated: 2026-06-17
last_verified: 2026-06-17
source_refs:
  - path: crates/warren-core/src/docker.rs
  - path: docs/product/user-flows.md
  - path: docs/planning/roadmap.md
owner: "@rfluid"
tags: [manuals, guide, docker, whatsapp]
---

# The docker bridge (F2, Step 6)

Goal: supervise the sidecar docker composes that back unofficial-API
integrations — the canonical case being the WhatsApp bridge — so the agent can
observe those chats and (gated) reply.

## Why a bridge

Official APIs (Discord, Jira) connect directly. Unofficial ones (WhatsApp) need
a local bridge process. Warren runs these as docker composes it can bring up,
health-check, and kill/relaunch — keeping the integration's lifecycle under the
orchestrator rather than something you babysit by hand.

## Supervise a compose

You supply the compose file; Warren drives its lifecycle:

```bash
warren docker up      ./integrations/whatsapp/docker-compose.yml
warren docker status  ./integrations/whatsapp/docker-compose.yml
warren docker restart ./integrations/whatsapp/docker-compose.yml    # recover a wedged bridge
warren docker down    ./integrations/whatsapp/docker-compose.yml
```

In the desktop UI this lives in the **Sync & Health** pane
([../ui/desktop.md](../ui/desktop.md)).

Requires `docker` (with the `compose` plugin) on `PATH`.

## Intended end-to-end flow

1. `warren docker up` the WhatsApp bridge compose; confirm `status` is healthy.
2. Bind a WhatsApp sensor scoped to the chat(s) you care about
   ([bind-sensors.md](bind-sensors.md)).
3. On a tick the agent reads new messages and proposes replies → each reply is a
   **gated** `whatsapp.send` draft you edit and approve
   ([approval-workflow.md](approval-workflow.md)). `whatsapp.send` is outward,
   so it is **always** human-approved — never silent.

## Status

The supervisor commands (`up`/`down`/`restart`/`status`) are wired. The actual
WhatsApp bridge compose plus its sensor and `whatsapp.send` adapter are the
remaining Step 6 work (see
[`docs/planning/roadmap.md`](../../docs/planning/roadmap.md)). Until then,
`warren docker …` works against any compose file you point it at, and outward
sends land in the local `state/outbox.jsonl` stand-in for the wire.

> The unofficial WhatsApp bridge is for **personal use**; mind the ToS/risk
> (open question Q4).
