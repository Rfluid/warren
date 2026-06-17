#!/usr/bin/env python3
"""Detect documentation drift.

Walks all *.md files in the repo, parses YAML frontmatter, and for each
declared `source_refs` entry compares the file's last-modifying commit
to the recorded `sha_at_verify`. Reports drift and missing required fields.

Usage: framework/scripts/doc-staleness.py [root]

Exit codes:
  0 — no drift, no missing fields
  1 — drift or missing fields detected
  2 — could not find .agent/ (no install)
"""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

FRONTMATTER_RE = re.compile(r"\A---\s*\n(.*?)\n---\s*\n", re.DOTALL)
REQUIRED_FIELDS = ("status", "last_updated", "last_verified")
# Paths under which we require frontmatter on .md files (durable docs about the system).
REQUIRE_FRONTMATTER_PREFIXES = (
    ".agent/context/",
    ".agent/skills/",
    ".agent/workflows/",
    ".agent/prompts/",
    ".agent/memory/INDEX.md",
    ".agent/memory/facts/",
    ".agent/memory/patterns/",
    ".agent/memory/lessons/",
    ".agent/audit/INDEX.md",
    "framework/docs/",
    "framework/prompts/",
    "framework/README.md",
    "framework/AGENTS.md",
    "AGENTS.md",
    "CLAUDE.md",
)
# Paths/dirs we never check (transient task records, placeholder templates, vendor dirs).
# `/templates/` matches anywhere in the path so skill-level templates (e.g.
# `.agent/skills/<name>/templates/`) and framework templates are both exempt.
SKIP_SUBSTRINGS = (
    "/node_modules/",
    "/.git/",
    "/dist/",
    "/build/",
    "/.agent/audit/tasks/",
    "/templates/",
    "/framework/migrations/",
)


def find_root(start: Path) -> Path | None:
    p = start.resolve()
    while p != p.parent:
        if (p / ".agent").is_dir():
            return p
        p = p.parent
    return None


def parse_frontmatter(text: str) -> dict | None:
    """Tiny YAML subset parser. Handles top-level scalars and `source_refs:` list of {path, sha_at_verify}."""
    m = FRONTMATTER_RE.match(text)
    if not m:
        return None
    raw = m.group(1)
    data: dict = {}
    lines = raw.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip() or line.lstrip().startswith("#"):
            i += 1
            continue
        if not line.startswith(" ") and not line.startswith("\t") and ":" in line:
            key, _, val = line.partition(":")
            key = key.strip()
            val = val.strip()
            # source_refs as a list of mapping
            if key == "source_refs" and val == "":
                refs: list[dict] = []
                cur: dict = {}
                i += 1
                while i < len(lines) and (lines[i].startswith(" ") or lines[i].startswith("\t") or lines[i].lstrip().startswith("-")):
                    sub = lines[i]
                    stripped = sub.lstrip()
                    if stripped.startswith("- "):
                        if cur:
                            refs.append(cur)
                            cur = {}
                        item = stripped[2:].strip()
                        if ":" in item:
                            k, _, v = item.partition(":")
                            cur[k.strip()] = v.strip()
                    elif ":" in stripped:
                        k, _, v = stripped.partition(":")
                        cur[k.strip()] = v.strip()
                    i += 1
                if cur:
                    refs.append(cur)
                data["source_refs"] = refs
                continue
            # strip surrounding quotes if present
            if (val.startswith('"') and val.endswith('"')) or (val.startswith("'") and val.endswith("'")):
                val = val[1:-1]
            data[key] = val
        i += 1
    return data


def head_sha(root: Path, path: str) -> str | None:
    try:
        r = subprocess.run(
            ["git", "-C", str(root), "log", "-1", "--format=%H", "--", path],
            capture_output=True, text=True, check=True
        )
        sha = r.stdout.strip()
        return sha or None
    except subprocess.CalledProcessError:
        return None


def main(argv: list[str]) -> int:
    start = Path(argv[1]) if len(argv) > 1 else Path(".")
    root = find_root(start)
    if not root:
        print("ERROR: could not find .agent/ in any ancestor", file=sys.stderr)
        return 2

    drift: list[str] = []
    missing: list[str] = []
    refs_checked = 0
    docs_checked = 0

    for md in root.rglob("*.md"):
        full = str(md)
        if any(s in full for s in SKIP_SUBSTRINGS):
            continue
        try:
            text = md.read_text(encoding="utf-8")
        except OSError:
            continue
        fm = parse_frontmatter(text)
        rel = md.relative_to(root)
        rel_str = str(rel)

        # Required-frontmatter check: file path matches a required prefix OR is exactly a required filename
        is_required = any(rel_str.startswith(p) or rel_str == p for p in REQUIRE_FRONTMATTER_PREFIXES)
        if is_required:
            if fm is None:
                missing.append(f"{rel_str}: missing frontmatter entirely")
                continue
            for field in REQUIRED_FIELDS:
                if field not in fm:
                    missing.append(f"{rel_str}: missing `{field}`")
            docs_checked += 1
        elif fm is None:
            continue

        refs = fm.get("source_refs") or []
        if not isinstance(refs, list):
            continue
        for ref in refs:
            if not isinstance(ref, dict):
                continue
            path = ref.get("path")
            if not path or path.startswith("<"):  # placeholder like <relative-path>
                continue
            sha = ref.get("sha_at_verify")
            if sha and sha.startswith("<"):
                sha = None
            current = head_sha(root, path)
            refs_checked += 1
            if current is None:
                drift.append(f"{rel_str}: source_ref `{path}` not in git history")
            elif sha and sha != current:
                drift.append(f"{rel_str}: source_ref `{path}` moved {sha[:7]} -> {current[:7]}")
            elif not sha:
                drift.append(f"{rel_str}: source_ref `{path}` has no `sha_at_verify` (recommended for drift detection)")

    if missing:
        print("== MISSING REQUIRED FRONTMATTER ==")
        for m in missing:
            print(f"  {m}")
    if drift:
        if missing:
            print()
        print("== DRIFT ==")
        for d in drift:
            print(f"  {d}")
    if not missing and not drift:
        print(f"OK — {docs_checked} docs checked, {refs_checked} source_refs verified, no drift")
        return 0
    print()
    print(f"Summary: {len(missing)} missing, {len(drift)} drift, ({docs_checked} docs / {refs_checked} refs scanned)")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
