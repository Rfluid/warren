#!/usr/bin/env bash
# Upgrade an existing framework install.
# Usage: framework/upgrade.sh /path/to/target-repo
# Replaces framework/ with the source version, then runs any matching migrations.
# Never touches .agent/ content.
set -euo pipefail

# --- semver helpers ---
# Uses sort -V (version sort). Replace with real semver if/when needed.
version_ge() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$1" ]; }
version_le() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | head -1)" = "$1" ]; }

TARGET="${1:-}"
if [ -z "$TARGET" ]; then
  echo "Usage: $0 /path/to/target-repo" >&2
  exit 1
fi
TARGET="$(cd "$TARGET" && pwd)"
SOURCE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ ! -d "$TARGET/framework" ]; then
  echo "ERROR: no existing framework/ in $TARGET — run install.sh first" >&2
  exit 2
fi

CURRENT="$(cat "$TARGET/framework/VERSION" 2>/dev/null || echo "0.0.0")"
LATEST="$(cat "$SOURCE_DIR/VERSION")"

echo "Upgrading $TARGET: $CURRENT -> $LATEST"

if [ "$CURRENT" = "$LATEST" ]; then
  echo "Already at $LATEST. Re-syncing framework/ anyway (safe)."
fi

# 1. Replace framework/ (instance .agent/ is untouched)
if command -v rsync >/dev/null 2>&1; then
  rsync -a --delete \
    --exclude '.DS_Store' \
    --exclude '__pycache__' \
    "$SOURCE_DIR/" "$TARGET/framework/"
else
  rm -rf "$TARGET/framework"
  mkdir -p "$TARGET/framework"
  cp -R "$SOURCE_DIR/." "$TARGET/framework/"
fi

# 2. Run migrations for any version in (CURRENT, LATEST]
# Migration filenames: framework/migrations/<from>-to-<to>.sh
# Each script takes the target dir as $1 and must be idempotent.
if [ -d "$SOURCE_DIR/migrations" ]; then
  while IFS= read -r mig; do
    [ -f "$mig" ] || continue
    base="$(basename "$mig" .sh)"
    case "$base" in
      *-to-*) ;;
      *) continue ;;
    esac
    from="${base%%-to-*}"
    to="${base#*-to-}"
    # Apply if `from` >= CURRENT and `to` <= LATEST and `from` != `to`
    if version_ge "$from" "$CURRENT" && version_le "$to" "$LATEST" && [ "$from" != "$to" ]; then
      echo "Running migration $base..."
      bash "$mig" "$TARGET"
    fi
  done < <(find "$SOURCE_DIR/migrations" -maxdepth 1 -type f -name '*.sh' | sort -V)
fi

# 3. Re-chmod scripts in target
chmod +x "$TARGET/framework/install.sh" "$TARGET/framework/upgrade.sh" 2>/dev/null || true
find "$TARGET/framework/scripts" -type f \( -name '*.sh' -o -name '*.py' \) -exec chmod +x {} +
find "$TARGET/framework/migrations" -type f -name '*.sh' -exec chmod +x {} + 2>/dev/null || true

echo "Done. Now at $LATEST."
