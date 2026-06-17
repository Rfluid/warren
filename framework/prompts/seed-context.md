---
title: Seed context for a new repo
status: current
version: 0.1.0
last_updated: 2026-05-06
last_verified: 2026-05-06
source_refs: []
owner: "@rfluid"
tags: [framework, prompt]
---

# Seed context

Use this when you've just installed the framework in a fresh repo and need to populate `.agent/context/`.

## Prompt

> You're seeding the agent context for this repo. Open an audit task first (`bash framework/scripts/new-task.sh "seed agent context"`).
>
> Read the README, top-level config, package manifests (package.json, pyproject.toml, etc.), and a representative slice of source. Then populate:
>
> - `.agent/context/repos.md` — what is this codebase? Top-level structure. List sub-projects/services with one-line purposes.
> - `.agent/context/conventions.md` — code style, branching, testing, doc, deployment conventions you can infer from CI configs, README, existing code patterns. Keep it factual; mark inferences as such.
> - `.agent/context/glossary.md` — domain terms specific to this codebase (anything you had to look up).
> - `.agent/context/team.md` — owners and CODEOWNERS-equivalent info if you can find it. Mark as `status: draft` if you can't verify.
>
> Frontmatter is required (see `framework/docs/frontmatter.md`). For each doc, set `source_refs` to the files you derived the content from, with `sha_at_verify` so the drift checker can detect when those sources change.
>
> When done, close the audit task and write a memory entry (`facts` or `pattern`) describing anything novel about this codebase that future agents would benefit from.
