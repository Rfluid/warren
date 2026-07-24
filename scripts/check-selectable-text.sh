#!/usr/bin/env bash
# check-selectable-text.sh — enforce the read-only-selectable-text pattern.
#
# Rule (see docs/engineering/ui-selectable-text.md): copyable read-only text is
# rendered through `app::selectable_text` (the `SelectableText` element and the
# `sel` / `sel_muted` / `sel_faint` helpers). That module is the ONLY place
# allowed to construct GPUI's raw `StyledText` / `InteractiveText`. Funnelling
# every selectable run through one element keeps selection + copy behaviour
# consistent and stops a regression to bespoke, non-selectable text.
#
# This guard fails if `StyledText` or `InteractiveText` appears anywhere in the
# warren-ui sources except the sanctioned module. It is intentionally narrow
# (one funnel rule, near-zero false positives); judgement about WHICH labels
# should be selectable lives in the doc's checklist + code review.
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

UI_SRC="crates/warren-ui/src"
SANCTIONED="$UI_SRC/app/selectable_text.rs"

RED='\033[0;31m'; GREEN='\033[0;32m'; RESET='\033[0m'

if [[ ! -f "$SANCTIONED" ]]; then
    echo -e "${RED}✗ selectable-text guard: $SANCTIONED is missing.${RESET}"
    echo "  The canonical SelectableText module must exist."
    exit 1
fi

# Find raw GPUI text primitives outside the sanctioned module.
hits="$(grep -rnE '\b(StyledText|InteractiveText)\b' "$UI_SRC" \
    --include='*.rs' 2>/dev/null \
    | grep -v "^$SANCTIONED:" || true)"

if [[ -n "$hits" ]]; then
    echo -e "${RED}✗ selectable-text guard: raw GPUI text primitive used outside app::selectable_text${RESET}"
    echo "$hits" | sed 's/^/    /'
    echo
    echo "  Render copyable read-only text via app::selectable_text (sel / sel_muted /"
    echo "  sel_faint), not a bespoke StyledText/InteractiveText. For an editable field"
    echo "  use TextInput. See docs/engineering/ui-selectable-text.md."
    exit 1
fi

echo -e "${GREEN}✓ selectable-text guard: all selectable text funnels through app::selectable_text${RESET}"
