---
title: "Resume: test MCP-proxy + doctor end to end"
status: current
version: 0.1.0
last_updated: 2026-06-19
last_verified: 2026-06-19
source_refs:
  - path: docs/engineering/mcp-proxy.md
  - path: docs/engineering/doctor.md
  - path: crates/warren-mcp/src/proxy.rs
owner: "@rfluid"
tags: [context, resume, mcp, doctor]
---

# Resume — test the MCP-proxy + doctor features

Handoff for a fresh session. **Goal of next session:** set up a real workspace using the
new features, exercise them, and document / write manuals for anything learned.

## Where things stand

- Branch **`feat/mcp-proxy-doctor`** (NOT pushed). 3 feature commits on top of the design
  commit: `feat` (impl) → `docs` (reconcile) → `test`. Installed via `just update`
  (release binaries `warren`, `warren-mcp`, `warren-ui` in `~/.local/bin`).
- Shipped Steps 7–9: MCP proxy gate, wrapped-server registry, approval-on-tool-call,
  workspace doctor. Resolves open-question Q3.
- Build/clippy clean; 9 core tests + full suite pass; `doc-staleness.py` 0 missing.
- Legacy `warren sensor`/`SensorKind` kept **additive** (still works; not yet removed).

## The model (read these first)

`docs/engineering/mcp-proxy.md`, `docs/engineering/doctor.md`. In one breath: the agent
talks only to `warren-mcp`; in `proxy <id>` mode it fronts an upstream comms MCP — read
tools pass through (scoped), tools in `WrapPolicy.approval_tools` become
`mcp:<server>.<tool>` approvals; on approve, **warren-core re-spawns the upstream** and
makes the real call with the human-edited draft. Doctor checks the workspace is
well-formed and offers deterministic fixes or a copyable agent prompt.

Key files: `crates/warren-core/src/{registry.rs (McpServer CRUD + .mcp.json regen),
mcp_client.rs (stdio JSON-RPC, re-spawn), actuators.rs (mcp:* branch), approval.rs,
doctor.rs}`; `crates/warren-mcp/src/proxy.rs`; UI panes in `crates/warren-ui/src/app.rs`
(`render_mcp`, `render_doctor`, `copy_block`).

## How to test (verified recipe)

A python fake upstream MCP exercises the whole path without a real bridge. Use a temp
`WARREN_HOME` so you don't touch real state.

```bash
SP=$(mktemp -d)
export WARREN_HOME="$SP/home"; REPO="$SP/repo"; mkdir -p "$REPO"
cat > "$SP/fake_mcp.py" <<'PY'
import sys, json
def send(o): sys.stdout.write(json.dumps(o)+"\n"); sys.stdout.flush()
for line in sys.stdin:
    line=line.strip()
    if not line: continue
    r=json.loads(line); i=r.get("id"); m=r.get("method")
    if i is None: continue
    if m=="initialize": send({"jsonrpc":"2.0","id":i,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"fake","version":"0"}}})
    elif m=="tools/list": send({"jsonrpc":"2.0","id":i,"result":{"tools":[{"name":"list_messages","inputSchema":{"type":"object"}},{"name":"send_message","inputSchema":{"type":"object"}}]}})
    elif m=="tools/call":
        p=r.get("params",{}); n=p.get("name"); a=p.get("arguments",{})
        t="msg1\nmsg2" if n=="list_messages" else "UPSTREAM-SENT "+json.dumps(a,sort_keys=True)
        send({"jsonrpc":"2.0","id":i,"result":{"content":[{"type":"text","text":t}],"isError":False}})
    else: send({"jsonrpc":"2.0","id":i,"error":{"code":-32601,"message":"no"}})
PY
warren workspace add work "$REPO"
warren mcp add work whatsapp python3 --arg="$SP/fake_mcp.py"
warren mcp wrap work whatsapp --approval-tool send_message --scope '{"chats":["x@s"]}'
warren mcp list work
warren doctor check work          # expect upstream-on-path OK now (python3 on PATH)
cat "$REPO/.mcp.json"             # whatsapp entry uses ["proxy","whatsapp"]

# Drive the proxy directly (what the agent would do):
printf '%s\n' \
 '{"jsonrpc":"2.0","id":1,"method":"initialize"}' \
 '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
 '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_messages","arguments":{}}}' \
 '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"send_message","arguments":{"chat":"x@s","message":"hi"}}}' \
 | WARREN_WORKSPACE=work warren-mcp proxy whatsapp 2>/dev/null
# id3 = upstream msgs; id4 = {"outcome":"pending","id":"apr_…"}

APR=$(warren queue list work | awk '/mcp:whatsapp/{print $1; exit}')
warren queue approve work "$APR" --draft "Hi boss, handled."   # re-spawns upstream, sends edited draft
```

CLI gotcha: `--arg=--flag` must use `=` for leading-dash values (clap). `--env=K=V` likewise.

## What to test next (the actual session goal)

1. **Real MCP**, not the fake: pick/install a real comms MCP (criteria in
   `manuals/mcp-servers.md`), register + wrap it, confirm read passthrough + gated send.
   Document the exact server + classification in `manuals/mcp-servers.md` (the recommended
   table is a TBD placeholder — fill a real row).
2. **Agent loop**: run the workspace agent (`warren run work "<prompt>"` or interactive)
   and confirm it sees the proxied tools and that a send becomes a queue approval. Capture
   any rough edges (tool naming, scope, draft extraction `DRAFT_KEYS`).
3. **UI**: launch `warren-ui`, exercise the **MCP servers** + **Doctor** panes (register,
   Fix button, copy block). Not visually verified yet — watch for layout/interaction bugs.
4. **Doctor coverage**: add checks for any new setup step you hit (conventions invariant 7).

## Known gaps / decisions to revisit

- `SensorKind`/`Sensor`/`cursors` table still present (additive). Removal + migration is a
  follow-up — see `docs/planning/roadmap.md` "Remaining".
- ~~Scope enforcement (`WrapPolicy.scope`) is stored but not yet enforced~~ **DONE
  (2026-06-19, Q3a resolved).** `WrapPolicy::check_scope` (warren-types) enforces
  `chats`/`channels` allow-lists on reads + gated sends; proxy `call_tool` + `actuators.rs`
  (defense-in-depth) call it; doctor check `mcp.scope.<id>`. Unknown dims (e.g. `jql`)
  advisory only. See `docs/engineering/mcp-proxy.md` "Scope enforcement". Optional future:
  argument *rewriting* (clamp instead of reject).
- Draft write-back on approve is heuristic (`actuators.rs` `DRAFT_KEYS` =
  message/body/text/content). Real MCPs may use other arg names — verify per server.
- `mcp_client` re-spawns the upstream per call (no daemon); assumes reconnect-safe. Fine
  for fake/bridge-backed; revisit for stateful upstreams (Q3d).

## Global MCP mode (this repo is wired)

`warren-mcp` now has a **global/management mode**: `WARREN_WORKSPACE` unset or `*` →
manage workspaces/agents/MCP-servers + run any per-workspace tool with a `workspace` arg.
Still no approve/reject (invariant 2 is global). The source repo ships a committed
`.mcp.json` wiring `warren` with `WARREN_WORKSPACE=*`, so an agent working on warren can
drive it directly — **restart the MCP client to load it.** Code: `warren-mcp/src/main.rs`
(`handle_line_global`) + `tools.rs` (`list_global`/`call_global`). Docs: `manuals/mcp.md`
"Global (management) mode".

Self-test (the warren tools should appear next session): `workspace_list`, then
`workspace_add` a scratch dir, `task_create {workspace, title}`, `doctor_check {workspace}`.

## Working rules (don't skip)

- Surface parity: engine-first, then CLI/UI/MCP (`.agent/context/conventions.md`,
  invariants 6 + 7). Memory patterns: `warren-mcp-proxy-gate`, `doctor-extensibility`,
  `zed-style-copy-block`.
- Task lifecycle + doc frontmatter `last_verified` refresh on touched docs. Commit on the
  `feat/mcp-proxy-doctor` branch.
- Delete this resume file once the testing session has folded its findings into the real
  docs/manuals.
