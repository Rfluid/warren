#!/usr/bin/env bash
# check-selectable-text.sh — enforce the read-only-selectable-text pattern.
#
# Rule (see docs/engineering/ui-selectable-text.md): copyable read-only text is
# rendered through `app::selectable_text` — the thin Warren adapter over the
# `gpui-selectable-text` crate. It is the ONLY place in warren-ui allowed to
# build a `SelectableText` directly, because it is where the copy policy, the
# selection theme, identifier word rules, right-click routing and drag-autoscroll
# get attached. Everything else calls `sel` / `sel_ident` / `sel_styled` /
# `sel_linked` (or the `sel_muted` / `sel_faint` / `sel_chip` wrappers).
#
# Two funnel checks, both intentionally narrow (near-zero false positives):
#
#   1. Raw GPUI text primitives (`StyledText` / `InteractiveText`) must not
#      appear in warren-ui at all any more. Wrapping them is the crate's job.
#   2. `SelectableText::new` must not appear in warren-ui outside the adapter.
#
# Judgement about WHICH labels should be selectable lives in the doc's checklist
# plus code review; a grep cannot make that call.
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

UI_SRC="crates/warren-ui/src"
ADAPTER="$UI_SRC/app/selectable_text.rs"
# Crate *name*, not a path: the element is consumed from crates.io through the
# workspace dependency. There is nothing in-tree left to check for, and this
# guard is about the funnel inside warren-ui anyway.
CRATE="gpui-selectable-text"

RED='\033[0;31m'; GREEN='\033[0;32m'; RESET='\033[0m'

fail=0

if [[ ! -f "$ADAPTER" ]]; then
    echo -e "${RED}✗ selectable-text guard: $ADAPTER is missing.${RESET}"
    echo "  The Warren adapter over gpui-selectable-text must exist."
    exit 1
fi

# Comment-only lines are prose (the rule is documented in the adapter's module
# docs), so they never count as a violation.
strip_comments() { grep -vE ':[0-9]+:[[:space:]]*(//|\*|/\*)' || true; }

# 1. Raw GPUI text primitives anywhere in warren-ui.
hits="$(grep -rnE '\b(StyledText|InteractiveText)\b' "$UI_SRC" \
    --include='*.rs' 2>/dev/null | strip_comments || true)"

if [[ -n "$hits" ]]; then
    echo -e "${RED}✗ selectable-text guard: raw GPUI text primitive used in warren-ui${RESET}"
    echo "$hits" | sed 's/^/    /'
    echo
    echo "  warren-ui no longer wraps StyledText/InteractiveText itself — that is"
    echo "  $CRATE's job. Render copyable read-only text via"
    echo "  app::selectable_text (sel / sel_ident / sel_styled / sel_linked); for an"
    echo "  editable field use TextInput. See docs/engineering/ui-selectable-text.md."
    fail=1
fi

# 2. Direct element construction outside the adapter.
hits="$(grep -rnE '\bSelectableText::(new|default)\b' "$UI_SRC" \
    --include='*.rs' 2>/dev/null \
    | strip_comments | grep -v "^$ADAPTER:" || true)"

if [[ -n "$hits" ]]; then
    echo -e "${RED}✗ selectable-text guard: SelectableText built outside app::selectable_text${RESET}"
    echo "$hits" | sed 's/^/    /'
    echo
    echo "  Go through sel / sel_ident / sel_styled / sel_linked so the run picks up"
    echo "  Warren's copy policy, selection theme, word rules, right-click routing"
    echo "  and drag-autoscroll. See docs/engineering/ui-selectable-text.md."
    fail=1
fi

if [[ "$fail" -ne 0 ]]; then
    exit 1
fi

echo -e "${GREEN}✓ selectable-text guard: all selectable text funnels through app::selectable_text${RESET}"
