---
title: "Warren — MCP proxy gate (wrapped MCP servers)"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: crates/warren-core/src/approval.rs
  - path: crates/warren-core/src/actuators.rs
  - path: crates/warren-core/src/mcp_client.rs
  - path: crates/warren-core/src/registry.rs
  - path: crates/warren-mcp/src/proxy.rs
  - path: crates/warren-mcp/src/tools.rs
  - path: docs/product/user-flows.md
owner: "@rfluid"
tags: [docs, architecture, mcp, sensors]
---

# MCP proxy gate

> **Status: implemented** (roadmap Steps 7–8, 2026-06-19). Resolves open-question
> **Q3** (MCP transport for sensors/actuators). The legacy enum-based sensor path
> still exists alongside (additive migration).

## Why

Warren originally planned to hand-write a `Sensor` trait + per-platform adapters
(Discord/WhatsApp/Jira). That re-implements work the **MCP ecosystem already does**
and locks the platform list into an enum. Instead: lean on real comms MCP servers, but
keep warren as the **source of truth for scope and the approval gate**. The mechanism
is a man-in-the-middle proxy.

## The core idea: warren is the only MCP the agent talks to

The agent never connects directly to an upstream comms MCP. Warren writes the
workspace `.mcp.json` so **every** upstream server is reached through a warren proxy
entry:

```jsonc
{ "mcpServers": {
    "warren":   { "command": "warren-mcp", "env": { "WARREN_WORKSPACE": "<id>" } },
    "whatsapp": { "command": "warren-mcp", "args": ["proxy", "whatsapp"],
                  "env": { "WARREN_WORKSPACE": "<id>" } }
}}
```

Because the agent only ever speaks to `warren-mcp`, warren is the single chokepoint:
scope-restriction and the human gate apply to **any** MCP tool, and warren — not the
upstream MCP — decides what is in scope. This is the architectural answer to "keep
warren as source of truth instead of relying on each MCP's own fine-grained scope."

## The proxy: `warren-mcp proxy <server-id>`

A new mode of the existing `warren-mcp` binary. It:

1. **Spawns the upstream MCP** named `<server-id>` (launch config from the workspace
   `.mcp.json` `warrenServers` key — see `McpServer` below) as a stdio child, with
   the workspace root as its working directory so repo-relative paths resolve.
2. **`tools/list`** — forwards the upstream tool list, **namespaced** to avoid
   collisions (`whatsapp__send_message`). Tools outside the configured scope are
   dropped from the list; the proxy may inject sane pagination/limit defaults so a
   careless call can't flood the agent's context.
3. **`tools/call`** — classifies the tool against the server's `WrapPolicy`:
   - **read / observe tool** → pass through to the upstream, optionally rewriting
     arguments to enforce scope (e.g. clamp a `chat_id` to the allowed set; reject
     out-of-scope ids). The result streams back to the agent.
   - **act tool in `approval_tools`** → **do not forward.** Create a warren
     `ApprovalRequest` (see below) and return `{"outcome":"pending","id":…}` to the
     agent. The upstream call happens later, only if a human approves.

A "sensor" is just an `McpServer` whose tools are all reads. An "actuator" is the set
of `approval_tools` on a wrapped server. There is no separate sensor concept anymore.

## Source of truth: `.mcp.json` `warrenServers` (`McpServer` + `WrapPolicy`)

Per-workspace, stored in the **workspace `.mcp.json`** under the top-level
`warrenServers` key — *not* the machine-local registry. Claude Code reads only
`mcpServers` (the warren-core entry + one `warren-mcp proxy <id>` stub per
server); the warren proxy reads `warrenServers`. `warren-core/src/mcp_file.rs`
owns reading/writing the file (and keeps `mcpServers` stubs in sync, preserving
unmanaged entries). The in-memory `Workspace.mcp_servers` is hydrated from this
file on registry open and is never serialized back to `registry.json`.

Values are kept **portable** (a committed `.mcp.json` is git-synced): a bare
`command` resolves via `PATH` (e.g. `node`), `args` are relative to the
workspace root, and `env` values may use `${VAR}`. On load they are resolved —
`env` expanded and the working directory (`cwd`) set to the workspace root.

```rust
struct McpServer {
    id: String,                 // "whatsapp" (the warrenServers map key)
    command: String,            // upstream launch command (bare = via PATH)
    args: Vec<String>,          // relative to the workspace root
    env: BTreeMap<String,String>, // values may contain ${VAR}
    wrap: WrapPolicy,
    // cwd: resolved workspace root, set on load; never serialized
}
struct WrapPolicy {
    approval_tools: Vec<String>, // tool names that MUST pass the gate (outward/destructive)
    read_tools: ReadTools,       // explicit allow-list, or `Rest` (everything not gated)
    scope: serde_json::Value,    // fine-grained scope (allowed chat/channel ids, JQL, ...)
}
```

- **Classification source.** For *recommended* MCPs (`manuals/mcp-servers.md`) warren
  ships a default classification. For any other MCP the human sets `approval_tools`
  when registering — and the hard invariant still holds: a tool classified outward can
  never be `Auto` (enforced by `is_outward` / the gate, never relaxed by config).
- **Scope** is a JSON object keyed by **enforceable dimensions** (resolves Q3a; see
  "Scope enforcement" below). Keys outside the known set are stored but advisory only.

## Scope enforcement (resolves Q3a)

`WrapPolicy.scope` is enforced by `WrapPolicy::check_scope` (in `warren-types`), called
on **every** mediated tool call — both reads and gated sends — before warren touches the
upstream or the gate. Warren, not the upstream MCP, is the source of truth for scope.

- **Shape.** `scope` is an object whose keys are enforceable *dimensions*, each mapping
  to an allow-list of ids: `{"chats": ["x@s.whatsapp.net"], "channels": ["123"]}`. Each
  dimension knows the upstream argument names that carry its id (`SCOPE_DIMENSIONS` in
  `warren-types`): `chats` ← `chat`/`chat_id`/`chat_jid`/`jid`/`recipient`/`to`;
  `channels` ← `channel`/`channel_id`/`channel_jid`. A dimension key warren does not
  know (e.g. Jira `jql`) is **advisory only** — stored, never enforced; the doctor flags
  it (`mcp.scope.<id>`).
- **Rule.** For each active dimension (non-empty allow-list): any referenced id outside
  the list → **denied** (reads and sends alike). A **gated** call that references no
  in-scope id for any active dimension → **denied** (fail-closed: a send must target an
  allowed conversation). A **read** that references no scoped id → **allowed**, so
  discovery/pagination is not broken. No enforceable scope declared → allowed
  (back-compat).
- **Where.** The proxy (`proxy.rs` `call_tool`) enforces on the agent path; a denied call
  returns `{"outcome":"denied","reason":…}`. `actuators.rs` (`mcp:*` branch) re-checks at
  **execution time** as defense-in-depth — a human-approved call still cannot target an
  out-of-scope conversation. The draft edit (`DRAFT_KEYS`) only changes message text, not
  the target, so the target stays fixed and scope-checked from propose through execute.

## Approval-on-tool-call

A wrapped act tool reuses the existing gate (`crates/warren-core/src/approval.rs`)
verbatim — no parallel mechanism:

- The proxy builds a `Proposal` with **`actuator = "mcp:<server>.<tool>"`**,
  `payload = <tool args>`, `draft = <extracted human-editable text>` (e.g. the message
  body for a send), `source = "agent:mcp"`, and calls `engine.propose`.
- `approval::decide` classifies it. Outward (per `is_outward` + the server's
  `approval_tools`) → always `RequireHuman`. It lands in the queue as `Pending`.
- The human reviews in the **Approvals** pane (UI) or `warren queue` (CLI): edit the
  draft, **approve**, **reject**, or **reject with feedback**.

### Execution on approve — core re-spawns the upstream MCP (decision)

When a human approves an `mcp:*` request, **warren-core** (not the agent's proxy, which
is long dead) performs the call:

- `actuators::execute` gains an `mcp:<server>.<tool>` branch. It uses a small MCP
  **client** in core to spawn the upstream server fresh, `initialize`, call the one
  tool with the (possibly human-edited) payload, capture the result, and close.
- **Assumption:** the upstream MCP is reconnect-safe — the live session (e.g. the
  WhatsApp bridge) lives in the docker compose, not the short-lived MCP shim. A
  **doctor check** validates this assumption per server. Stateful servers that can't
  tolerate re-spawn are the exception, not the rule (see open-questions).

### Reject / reject-with-feedback

- **Reject** → state `Rejected` (existing `approval::reject`); the upstream call never
  happens.
- **Reject with feedback** → add an optional `feedback: Option<String>` to
  `ApprovalRequest`; surface it back to the agent on its next `queue_show` / run so it
  learns why and can revise. Rejected requests are **kept** as a stale record (mirrors
  today's `reject`, which sets state rather than deleting) for audit/diffability.

## What the agent sees (and never sees)

- The agent sees `whatsapp__list_messages` (read, passes through) and
  `whatsapp__send_message` (act, returns `pending`). It cannot tell warren to approve —
  there is still **no `queue_approve`/`queue_reject`** on the MCP surface
  (`crates/warren-mcp/src/tools.rs`); that invariant is unchanged.
- A warren-**wrapped** server (`warrenServers`) is always reached through the proxy:
  a **doctor check** (`mcp.proxy-entries-match-registry`) fails if its `mcpServers`
  stub is missing or not in `proxy` mode. Direct (non-warren) MCPs are **allowed** —
  the human may wire an MCP the agent reaches without warren (e.g. a read-only HTTP
  service); they bypass the gate + scope by design and doctor lists them as an
  informational note (`mcp.direct-servers`). Wrap any that can send/edit.

## Relationship to the existing built-in actuators

`git.commit`, `task.*`, `memory.write`, and the outward `*.send` outbox still exist as
built-in actuators. The `mcp:<server>.<tool>` namespace is **additive** — the gate, the
two-class model, and `is_outward` are shared. Built-in `whatsapp.send` (git outbox) and
a wrapped `whatsapp__send_message` (real MCP) can coexist during migration; the outbox
is the offline/testing path, the wrapped MCP is the live path.

## `.mcp.json` structure

`mcp_file.rs` owns the file. It has two cooperating sections:

- **`mcpServers`** — what Claude Code reads. Warren manages the `warren` core
  entry plus one `warren-mcp proxy <id>` stub per `warrenServers` entry; any
  other entry (e.g. a direct HTTP MCP) is preserved untouched. The stubs bake in
  only ids + `WARREN_WORKSPACE`.
- **`warrenServers`** — the source of truth the proxy reads: the upstream launch
  config + `WrapPolicy` per server. Kept **portable** (bare `command`, relative
  `args`, `${VAR}` env), so the committed file is safe to git-sync across
  machines. Claude Code ignores this key.

Edits go through `mcp_file::{upsert_server, set_wrap, remove_server}`, which
rewrite `warrenServers` and re-derive the managed `mcpServers` stubs while
preserving unmanaged entries and unknown top-level keys.

## See also

- `docs/engineering/architecture.md` — where the proxy sits in the component map.
- `docs/engineering/data-model.md` — `McpServer`/`WrapPolicy`/`ApprovalRequest` types.
- `docs/engineering/doctor.md` — the checks that protect this design.
- `manuals/mcp-servers.md` — choosing + wrapping an MCP (recommended servers + criteria).
