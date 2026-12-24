# 10_VERSIONES — Versioning system of the three folders

> Normative document (created in guide version 3.1.0, decision `D-45`).
> Task `VER-01` creates the repository and builds-folder side of this system.

---

## 1. Why

The work lives in three folders that change at different speeds:

| Folder | Path | Holds |
|---|---|---|
| **GUIDE** | `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC` | this guide |
| **REPO** | `C:\Users\A\Proyectos\Openstrike` | the source code |
| **BUILDS** | `C:\Users\A\Proyectos\openstrike-juego` | the game builds downloaded from CI |

Before this system the guide folder was called `openstrikeguia v2` while holding
guide 3.x: **a folder name is not a version.** Rules:

1. Every folder has a machine-readable `VERSION` file at its root. The version is
   read from that file, never from the folder name.
2. The three root folder **names are fixed** (the paths above) so that no path in the
   guide can break. They never carry a version.
3. Every build folder inside BUILDS **does** carry the game version in its name.
4. Each session reads the three versions at the start and writes them in its
   report (§4).

## 2. Summary

| Folder | Version file | Scheme | Current value |
|---|---|---|---|
| GUIDE | `VERSION` + `CHANGELOG.md` | SemVer `G.M.P` (§3.1) | `3.1.0` |
| REPO | `VERSION` + `GUIDE_VERSION` + `CHANGELOG.md` (+ `Cargo.toml` workspace version, git tags) | SemVer `0.M.P` until 1.0.0 (§3.2) | `0.0.1` after `VER-01` (the repo has none before) |
| BUILDS | `VERSION` (layout version) + `INDEX.md` + `LATEST.txt`; each build folder has `BUILD.json` | integer layout version (§3.3) | `1` |

## 3. Schemes

### 3.1 Guide — `G.M.P`

- **MAJOR (G):** the stack, an invariant of `00_CONTEXTO.md`, the task numbering or
  the session protocol changes in a way that makes older task files wrong.
  (2 = Spanish/C guide; 3 = English/Rust guide.)
- **MINOR (M):** tasks, decisions, systems or tools are added or changed.
- **PATCH (P):** corrections that change no behaviour (typos, clearer wording, a
  link).
- The guide version is bumped **by the session that edits the guide**, together with
  an entry in `CHANGELOG.md`.

### 3.2 Repository — `0.M.P`

- Source of truth: the file `VERSION` (one line, `X.Y.Z`, no `v`).
- Once the Rust workspace exists (`M-1`) the same value is
  `[workspace.package] version` in the root `Cargo.toml`; both crates use
  `version.workspace = true`.
- **PATCH (+1):** every completed task or fix merged on `main` (the closing step of
  the session bumps it). A build version therefore identifies the last task.
- **MINOR (+1, PATCH reset to 0):** when a phase closes (criteria of
  `tareas/00_ORDEN_IMPLEMENTACION.md` §7):

  | Milestone | Version |
  |---|---|
  | `VER-01` done | `0.0.1` |
  | Phase 0 closed (`M-9` parity gate) | `0.1.0` |
  | Phase 2 closed | `0.2.0` |
  | Phase 3 closed | `0.3.0` |
  | Phase 4 closed | `0.4.0` |
  | `REL-01` done and authorised by the user | `1.0.0` |

- **MAJOR** stays `0` until the user authorises v1.
- `GUIDE_VERSION` (one line) records the guide version the repo last followed; a
  session updates it when it starts working with a newer guide.
- Other version numbers exist but are **not** folder versions and are not touched by
  this system: the network `version_protocolo` (`multiplayer/05`), the map format
  `version` (`MAP_FORMAT_VERSION`), and the version line of `settings.cfg` and
  `stats.cfg`.

### 3.3 Builds folder — layout version

- `VERSION` holds an **integer** that defines the folder layout (today `1`). It is
  incremented only if the layout below changes, and the change is recorded in the
  guide `CHANGELOG.md`.
- The layout (version 1):

```text
C:\Users\A\Proyectos\openstrike-juego\
├── VERSION                 ← "1"
├── INDEX.md                ← one row per build (appended by the script)
├── LATEST.txt              ← name of the newest build folder
└── v0.1.7_2026-12-03_run-123456789\     ← v<game-version>_<YYYY-MM-DD>_run-<run-id>
    ├── BUILD.json          ← manifest (§8)
    ├── openstrike.exe
    ├── SDL2.dll … (DLLs)
    └── assets\
```

## 4. When each session bumps what

1. **Start of the session:** read `VERSION` of GUIDE, REPO and BUILDS. Compatibility
   rule: if the **MAJOR** of the repo's `GUIDE_VERSION` differs from the MAJOR of the
   guide's `VERSION`, **stop and report** (the repository follows a guide that
   works differently). A difference in MINOR or PATCH is allowed; the session updates
   `GUIDE_VERSION` at the end.
2. **Implementation task closes:** bump the repository PATCH (or MINOR at a phase
   closing), update `Cargo.toml` if it exists, then `Cargo.lock` (`cargo update --workspace`; without
   `cargo`, the `version` line of the three `openstrike*` entries), add a `CHANGELOG.md` entry
   `- <task ID>: <one line>`, set `GUIDE_VERSION`, commit with the version in the
   message (`<ID>: ... (0.1.7)`), wait for green CI.
3. **Documentation-only session:** bump the guide version (§3.1) and add its
   `CHANGELOG.md` entry; the code is untouched. If the edit is in (or is synced to) the repo copy
   `docs/guide/`, set `GUIDE_VERSION` to the same value: `version-check` fails when they differ.
4. **After a green CI run:** run `scripts/download_build.sh` (§8); it creates the
   versioned build folder and the manifest.
5. **Report:** add the line
   `VERSIONS: guide <G.M.P> · repo <0.M.P>+<short-sha> · builds-layout <N>`.

## 5. `CHANGELOG.md` format (repo and guide)

```markdown
# CHANGELOG

## [0.1.7] — 2026-12-03
- M-4: map loader, zones and waypoints in Rust (golden parity green).

## [0.1.6] — 2026-12-02
- M-3: core foundations.
```

The top entry must equal `VERSION`. Dates are `YYYY-MM-DD`.

## 6. Git tags

- Tag `vX.Y.Z` on every **MINOR** bump and on the release (`v0.0.1`, `v0.1.0`,
  `v0.2.0`, …, `v1.0.0`); not on every patch.
- The special tag `legacy-c-final` marks the last commit that contains the C code
  (`M-10`).
- Tags are annotated (`git tag -a vX.Y.Z -m "..."`) and pushed with the commit.

## 7. Consistency check (`scripts/check_version.sh`, CI job `version-check`)

The job fails if any of these is false:

1. `VERSION` matches `^[0-9]+\.[0-9]+\.[0-9]+$`.
2. The first `## [x.y.z]` entry of `CHANGELOG.md` equals `VERSION`.
3. If `Cargo.toml` exists, its `[workspace.package] version` equals `VERSION`.
4. `GUIDE_VERSION` matches the same pattern.
5. If `docs/guide/VERSION` exists (the recommended copy of the guide inside the
   repo), it equals `GUIDE_VERSION`.

Script (created by `VER-01`):

```bash
#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
fail() { echo "version-check: $*" >&2; exit 1; }
pat='^[0-9]+\.[0-9]+\.[0-9]+$'
V=$(tr -d ' \r\n' < "$ROOT/VERSION")
echo "$V" | grep -Eq "$pat" || fail "VERSION '$V' is not X.Y.Z"
TOP=$(sed -n 's/^## \[\([0-9.]*\)\].*/\1/p' "$ROOT/CHANGELOG.md" | head -1)
[ "$TOP" = "$V" ] || fail "CHANGELOG top entry '$TOP' != VERSION '$V'"
if [ -f "$ROOT/Cargo.toml" ]; then
  CV=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' "$ROOT/Cargo.toml" | head -1)
  [ "$CV" = "$V" ] || fail "Cargo workspace version '$CV' != VERSION '$V'"
fi
GV=$(tr -d ' \r\n' < "$ROOT/GUIDE_VERSION")
echo "$GV" | grep -Eq "$pat" || fail "GUIDE_VERSION '$GV' is not X.Y.Z"
if [ -f "$ROOT/docs/guide/VERSION" ]; then
  DG=$(tr -d ' \r\n' < "$ROOT/docs/guide/VERSION")
  [ "$DG" = "$GV" ] || fail "docs/guide/VERSION '$DG' != GUIDE_VERSION '$GV'"
fi
echo "version-check OK: repo $V, guide $GV"
```

## 8. Versioned build download (`scripts/download_build.sh`)

Usage (Git Bash on Windows, `gh` logged in): `scripts/download_build.sh [workflow-file] [run-id]`.
The workflow defaults to `ci.yml` (use `build.yml` until `M-0`/`M-1` rename it). Without a
run id it takes the latest **successful** run of the commit checked out in REPO (`HEAD`) and stops
if there is none, so an older build is never downloaded by mistake. A failed download removes the
folder it created, so the command can simply be repeated.

```bash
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
```

`BUILD.json` fields (schema 1): `game_version`, `commit` (full hash of the run),
`run_id`, `workflow`, `artifact`, `downloaded` (date), `guide_version` (the guide in
force when the build was downloaded), `toolchain` (`c99-legacy` before the Rust
migration, otherwise the pinned nightly), `exe_sha256`.

The script never overwrites an existing build folder and stops when the commit has
no `VERSION` file.

## 9. Embedding the version in the game

- `M-1` makes the Cargo workspace version equal to `VERSION`.
- `M-9` makes `openstrike --version` print the game version, the short commit hash
  and the toolchain date, and writes the same line first in `openstrike.log`.
- The title bar and the main menu may show the version (`12b`), read from the same
  constant.

## 10. Changing the system

Any change to a scheme, a file name or the layout is a guide **MINOR** (or MAJOR if it
invalidates task files), recorded in `CHANGELOG.md` and in `07_DECISIONES.md`
(`D-45` is updated, not duplicated). If the layout of BUILDS changes, increment its
`VERSION` integer and add a migration note here.

Renaming a root folder is possible but expensive (every path in the guide is
literal). If it is ever done, replace the old path with the new one in all guide
files with one find-and-replace and bump the guide MINOR.
