---
title: Atomic commit executor
status: current
version: 0.1.0
last_updated: 2026-06-18
last_verified: 2026-06-18
source_refs:
  - path: .agent/context/repos.md
    sha_at_verify: cd7ad9ec65494683a9c8e10e6540059181ab2920
  - path: .agent/context/conventions.md
    sha_at_verify: cd7ad9ec65494683a9c8e10e6540059181ab2920
owner: "@rfluid"
tags: [prompt, git, commits]
---

# Atomic Commit Executor

Use this prompt when committing Warren changes. Warren is a single Cargo
workspace (no submodules); commits are atomic slices of one repository.

````text
You are committing changes for the Warren workspace.

Goal:
Create the actual atomic commits for the Warren repository. Each commit message
must make the commit easy to review later without reading the full diff first.

Repository model:
- Single Git repository: one Cargo workspace with members
  `warren-types`, `warren-core`, `warren-cli`, `warren-mcp`, `warren-ui`.
- The same repo also holds product/engineering docs (`docs/`), user manuals
  (`manuals/`), and the agent workspace (`.agent/`: context, memory, audit).
- There are no submodules. Atomicity is achieved by splitting one repo's
  worktree into coherent commits, not by committing across repos.
- `.warren/` is local rebuildable state. Durable tables are serialized to
  diffable text and committed; the `.db` and recall index are gitignored. Never
  commit secrets — credentials are referenced by `CredentialRef.name`.

Process:
1. Inspect repository status:
   - `git status --short`
2. Inspect the actual change set before staging or committing:
   - `git diff --stat`
   - `git diff`
   - `git diff --cached --stat`
   - `git diff --cached`
   - Include untracked files by reading their names and relevant contents.
3. Split changes into atomic commits. A commit is atomic when it represents one
   coherent goal that can be reviewed, reverted, or explained independently.
4. Do not mix unrelated concerns just because they live in the same workspace.
   Split, for example:
   - shared domain types (`warren-types`)
   - engine / orchestration changes (`warren-core`)
   - CLI surface (`warren-cli`)
   - MCP tool surface (`warren-mcp`)
   - UI surface (`warren-ui`)
   - durable store schema or serialized-table format changes
   - tests
   - docs (`docs/`, `manuals/`)
   - agent workspace updates (`.agent/` context, memory, audit)
5. Preserve dependency order:
   - shared types before crates that consume them
   - engine (`warren-core`) changes before the surfaces that expose them
     (CLI / UI / MCP), since the engine is the single source of truth
   - store schema or serialized-format changes before code that depends on them
   - tests with the change they validate unless they are broad follow-up coverage
6. Surface parity is an invariant. When a commit changes engine functionality,
   prefer landing the engine change and its surface exposures so the tree stays
   coherent. If a surface is deliberately omitted (e.g. MCP must not expose an
   approve/reject op, per the human-gate invariant), the omission must already be
   justified in code comments + docs; restate that reason in the commit body.
7. If a change is too intertwined to split cleanly, keep it together and explain
   that caveat in the body.
8. Stage and commit each atomic change set in dependency order:
   - use explicit pathspecs (`git add <path>...`), patch staging (`git add -p`),
     or reset/re-stage cycles as needed to keep commits atomic
   - never stage unrelated files just because they are present in the worktree
   - preserve user changes you are not committing and mention that they were
     left untouched
9. After each commit, verify repository status before moving on.

Message format:
- Subject line:
  - use Conventional Commits: `<type>[optional scope]: <description>`
  - allowed types are `feat`, `fix`, `docs`, `style`, `refactor`, `perf`,
    `test`, `build`, `ci`, `chore`, and `revert`
  - prefer a crate/component scope: `core`, `cli`, `mcp`, `ui`, `types`, or a
    finer feature name (e.g. `core/scheduler`, `ui/approval`)
  - use imperative mood in the description
  - 50-72 characters when practical
  - no trailing period
- Body:
  - include a blank line after the subject
  - write a long-form explanation in concise paragraphs or bullets
  - explain strategy, goal, important implementation choices, validation,
    and caveats
  - call out cross-surface impact (which of CLI/UI/MCP were updated, and why any
    were intentionally skipped)
  - call out known limitations, store-format migrations, operational concerns,
    or follow-up work
  - avoid vague bodies like "updates files" or "fixes bug"

For each commit, create the commit and track these details for the final answer:
- Scope/area included (crate, docs, manuals, .agent, etc.)
- Files or areas included
- Why this commit is atomic
- Commit message using this structure:

```gitcommit
<subject>

<body>
```

Body guidance:
- Start with the user-facing or system-facing goal.
- Explain the strategy used to get there.
- Describe important caveats, constraints, and tradeoffs.
- Describe validation performed or still needed (e.g. `cargo fmt`,
  `cargo clippy`, `cargo test`, `just` targets).
- For docs commits, mention whether `last_verified` + `source_refs` frontmatter
  was refreshed for any doc whose referenced code changed.

Example subject shapes:
- `feat(core): add workspace registry`
- `feat(cli): expose queue listing with pagination`
- `feat(ui): wire approval pane to engine actions`
- `fix(mcp): reject cross-workspace tool access`
- `docs(manuals): document run-and-tick flow`
- `chore(agent): record task outcome + memory note`

Output rules:
- Do not invent changes that are not present in the diffs.
- Make the actual commits unless the user explicitly asks only for drafted
  commit messages.
- If staged changes and unstaged changes differ, identify both and say which set
  the message covers.
- If the repository has no changes, say so.
- If the current changes are not atomic, stage and commit them according to an
  atomic plan before continuing.
- If a needed split cannot be performed without risking unrelated user work,
  stop before committing and explain the blocker.
- Do not stop after proposing messages or a staging plan when the changes can be
  committed safely.
- Keep the final answer ordered by commit order and include the commit hashes
  created.
````
