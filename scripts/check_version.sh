#!/usr/bin/env bash
# Version consistency check for OpenStrike
# Runs in CI on every push and PR. Fails if any check is violated.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
fail() { echo "version-check: $*" >&2; exit 1; }

pat='^[0-9]+\.[0-9]+\.[0-9]+$'

# 1. VERSION file exists and matches SemVer
V=$(tr -d ' \r\n' < "$ROOT/VERSION")
echo "$V" | grep -Eq "$pat" || fail "VERSION '$V' is not X.Y.Z"

# 2. CHANGELOG.md top entry equals VERSION
TOP=$(sed -n 's/^## \[\([0-9.]*\)\].*/\1/p' "$ROOT/CHANGELOG.md" | head -1)
[ "$TOP" = "$V" ] || fail "CHANGELOG top entry '$TOP' != VERSION '$V'"

# 3. If Cargo.toml exists, its workspace.version equals VERSION
if [ -f "$ROOT/Cargo.toml" ]; then
  CV=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' "$ROOT/Cargo.toml" | head -1)
  [ "$CV" = "$V" ] || fail "Cargo workspace version '$CV' != VERSION '$V'"
fi

# 4. GUIDE_VERSION exists and matches SemVer
GV=$(tr -d ' \r\n' < "$ROOT/GUIDE_VERSION")
echo "$GV" | grep -Eq "$pat" || fail "GUIDE_VERSION '$GV' is not X.Y.Z"

# 5. If docs/guide/VERSION exists (copy inside repo), it equals GUIDE_VERSION
if [ -f "$ROOT/docs/guide/VERSION" ]; then
  DG=$(tr -d ' \r\n' < "$ROOT/docs/guide/VERSION")
  [ "$DG" = "$GV" ] || fail "docs/guide/VERSION '$DG' != GUIDE_VERSION '$GV'"
fi

echo "version-check OK: repo $V, guide $GV"
