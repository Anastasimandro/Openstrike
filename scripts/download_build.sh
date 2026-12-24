#!/usr/bin/env bash
# Downloads the Windows artifact of a green CI run into a versioned folder.
set -euo pipefail

SLUG="Anastasimandro/Openstrike"
REPO_DIR="${OPENSTRIKE_REPO:-C:/Users/A/Proyectos/Openstrike}"
BUILDS_DIR="${OPENSTRIKE_BUILDS:-C:/Users/A/Proyectos/openstrike-juego}"
GUIDE_DIR="${OPENSTRIKE_GUIDE:-C:/Users/A/Proyectos/openstrikeguia v2/PLAN_MAESTRO_ECC}"
WORKFLOW="${1:-ci.yml}"
RUN_ID="${2:-}"

if [ -z "$RUN_ID" ]; then
  HEAD_SHA=$(git -C "$REPO_DIR" rev-parse HEAD)
  RUN_ID=$(gh run list -R "$SLUG" --workflow "$WORKFLOW" --commit "$HEAD_SHA" --status success \
           --limit 1 --json databaseId --jq '.[0].databaseId')
fi

{ [ -n "$RUN_ID" ] && [ "$RUN_ID" != "null" ]; } || { echo "ERROR: no successful run of $WORKFLOW for HEAD (wait for CI, or pass a run id)" >&2; exit 1; }

SHA=$(gh run view "$RUN_ID" -R "$SLUG" --json headSha --jq '.headSha')
git -C "$REPO_DIR" fetch origin --quiet
GAME_VERSION=$(git -C "$REPO_DIR" show "$SHA:VERSION" 2>/dev/null | tr -d ' \r\n' || true)

case "$GAME_VERSION" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "ERROR: commit $SHA has no valid VERSION file (older than VER-01?)" >&2; exit 1 ;;
esac

TOOLCHAIN=$(git -C "$REPO_DIR" show "$SHA:rust-toolchain.toml" 2>/dev/null \
            | sed -n 's/^channel *= *"\(.*\)".*/\1/p' || true)
[ -n "$TOOLCHAIN" ] || TOOLCHAIN="c99-legacy"

GUIDE_VERSION=$(tr -d ' \r\n' < "$GUIDE_DIR/VERSION")
DATE=$(date +%Y-%m-%d)
NAME="v${GAME_VERSION}_${DATE}_run-${RUN_ID}"
DEST="$BUILDS_DIR/$NAME"

[ ! -e "$DEST" ] || { echo "ERROR: $DEST already exists" >&2; exit 1; }
mkdir -p "$DEST"
# A half-downloaded folder would make the next attempt fail with "already exists".
trap 'rm -rf "$DEST"' EXIT

[ -f "$BUILDS_DIR/VERSION" ] || echo 1 > "$BUILDS_DIR/VERSION"

gh run download "$RUN_ID" -R "$SLUG" --dir "$DEST" --name openstrike-windows-x64

if [ -f "$DEST/openstrike.exe" ]; then
  EXE_SHA=$(sha256sum "$DEST/openstrike.exe" | cut -d' ' -f1)
else
  EXE_SHA="none"
fi

cat > "$DEST/BUILD.json" <<JSON
{
  "schema": 1,
  "game_version": "$GAME_VERSION",
  "commit": "$SHA",
  "run_id": $RUN_ID,
  "workflow": "$WORKFLOW",
  "artifact": "openstrike-windows-x64",
  "downloaded": "$DATE",
  "guide_version": "$GUIDE_VERSION",
  "toolchain": "$TOOLCHAIN",
  "exe_sha256": "$EXE_SHA"
}
JSON

echo "$NAME" > "$BUILDS_DIR/LATEST.txt"

if [ ! -f "$BUILDS_DIR/INDEX.md" ]; then
  printf '# openstrike-juego index (layout 1)\n\n| Build folder | Game | Guide | Commit | Toolchain |\n|---|---|---|---|---|\n' > "$BUILDS_DIR/INDEX.md"
fi

echo "| $NAME | $GAME_VERSION | $GUIDE_VERSION | ${SHA:0:7} | $TOOLCHAIN |" >> "$BUILDS_DIR/INDEX.md"

trap - EXIT
echo "BUILD: $DEST"
