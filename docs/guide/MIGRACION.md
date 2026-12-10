# MIGRACION — From the Spanish/C guide (v2) to the English/Rust guide (v3.x)

> What was kept, what changed and what was removed or corrected, and why. The
> previous guide (v2) is **not** modified or deleted by this rewrite; keep it as
> legacy next to this one. File names are kept on purpose so that old links work.

---

## 1. What did not change

- The project identity, the invariants (except language/image/ENet-binding, see §2),
  the hardware budget, the 64 Hz / 20 Hz / 30 Hz rates, the authoritative-host
  design and every gameplay value of `06_REFERENCIA_GAME.md`.
- The rule "one AI session = one task", the 15-section task template, the task
  IDs and file names, the milestone IDs `V-01…V-12`, the decision IDs `D-01…D-31`,
  the hypothesis IDs `H-01…H-12` and the future-work IDs `F-01…F-17`.
- The CI-first workflow and the automatic download of the Windows artifact.
- The directory layout of the guide (`sistemas/`, `multiplayer/`, `tareas/…`).

## 2. What changed because of the Rust decision

| Area | v2 | v3 |
|---|---|---|
| Language | C99 | Rust (pinned nightly, edition 2021) — `D-32` |
| Platforms | Windows + Linux | **Windows 7 SP1+ and Linux** — `D-33` |
| Structure | one C tree | two crates: safe `openstrike-core`, thin `openstrike` (+ `openstrike-net`) — `D-34` |
| JSON parser | hand-written | `serde_json` — `D-35` |
| Images | `stb_image` | `image` crate, PNG only — `D-35` |
| ENet | vendored C in `deps/enet` | `rusty_enet` crate (ENet 1.3.18 protocol) — `D-35` |
| Trigonometry in the simulation | C library | `libm` (deterministic across OSes) — `D-41` |
| Quality gates | ASan on the C build | fmt, clippy, tests on 2 OSes, Miri, cargo-deny, ASan on the glue, no-alloc test, fuzzing — `D-37`, `D-38` |
| Existing C code | the product | frozen reference in `legacy-c/` with golden traces — `D-36` |
| Migration work | — | new tasks `M-0` … `M-10`, `W7-1`, rewritten `I-1`, `I-2` |
| `04_REFERENCIA_C99.md` | C99 patterns | Rust rules (name kept) |

## 3. Problems of v2 that were corrected

| # | Problem found in v2 | Correction in v3 |
|---|---|---|
| 1 | `03_CODIGO_MAP.md` described commit `a78135c`; the real checkout was `020517a` and 4 commits behind `origin/main` | Rewritten against the real files; checkout sync is task `M-0`; pre-check in `01_FLUJO_AGENTE.md` §4 |
| 2 | The map omitted `broadphase`, `phys_log` and the real `phys_tick` order (step-up only after a wall block; crouch update) | Documented in `03` Part A.5 and `sistemas/02` §2 |
| 3 | `broadphase` was dead code, hard-coded to a 512×512×192 world | Integration task `M-5` (generic over map bounds, equivalence-tested) |
| 4 | A failed `audio_init()` aborted the game | `D-39`, task `M-8` |
| 5 | `phys_log` wrote files inside the simulation tick | `D-40`, feature-gated in `M-6` |
| 6 | CI downloaded `stb_image.h` from `master` over the vendored copy and fetched SDL2_mixer/`libxmp` without checksums | `D-43`, pins with SHA-256 (`M-2`) |
| 7 | `SV_STEPSIZE` was changed 18 → 32 on `origin/main`, contradicting protected `06` | Open decision `PD-1`; golden traces recorded for both values |
| 8 | `5c` was ✅ with its low-ceiling test skipped | `M-6` must execute it |
| 9 | `2b` ✅ with evidence that lives only on `origin/main` (textures missing in the audited checkout) | `M-0` records, `M-7` re-proves |
| 10 | The board counted 12 completed while 15 tasks were ✅ | `02_TAREAS.md` §1 arithmetic fixed |
| 11 | `10c` ("defuse progress is lost") contradicted `06` ("keeps it — decide in 10c") without a decision | `D-42` (provisional) + `PD-4` |
| 12 | `stats.json` (system doc) vs `stats.dat` (task 18) | single decision: `config/stats.cfg` |
| 13 | `sistemas/01` claimed both "1 draw call" and "9 draw calls" | explained per commit; budget stated |
| 14 | `HISTORICO` listed a non-existent `src/input.*` | removed; input lives in `main` |
| 15 | `01_FLUJO_AGENTE.md` had a BOM, corrupted characters in the "installable build" section and a duplicated heading | rewritten, UTF-8 without BOM, LF |
| 16 | Absolute user paths hard-coded everywhere (v2) | v3.0 used placeholders; **v3.1 writes the real paths in full** (table in `AGENTS.md` §9) |
| 17 | `gh run list … --limit 1` could download the wrong workflow's artifact | `--workflow ci.yml` + `--json … --jq` |
| 18 | `RECONCILIACION.md` claimed "no BOM" while a BOM existed | integrity checks are now run and their output recorded in §6 below |
| 19 | README stale | rewritten inside `M-9` (finding F-32) |
| 20 | `physics_test` did not assert the final distance to the wall | added in `M-6` |

## 4. What is **not** done by this rewrite (read before relying on it)

- **No code was written and no build was run.** The guide describes a plan;
  nothing in the repository changed.
- **Unverified technical facts** (they are marked as candidates or "to verify"
  inside the guide and are the first work of the tasks that own them):
  - the exact pinned nightly (`nightly-2026-10-14` is only a candidate; `M-2`
    decides it with a table of tried dates — `PD-2`);
  - that every crate (`sdl2`, `gl`, `image`, `serde_json`, `rusty_enet`,
    `getrandom`) passes the Windows 7 import gate;
  - the exact `rusty_enet` API at the pinned version (the guide shows the shape,
    not the signatures);
  - the `.cargo/config.toml` linker/`-L` settings for the vendored MinGW SDL2.
- **Windows 7 cannot be proven by CI.** CI checks the import table and runs Wine;
  only task `W7-1` on a real Windows 7 proves it.
- **Open decisions for the user:** `PD-1` (step size 18 vs 32), `PD-2` (nightly
  date, resolved by `M-2`), `PD-3` (authorise phases 2–4 after the migration),
  `PD-4` (confirm defuse progress is lost).
- `06_REFERENCIA_GAME.md` was **translated**; its values were not touched, but its
  hash differs from the Spanish original (see §5).

## 5. Protected document `06`

| Version | SHA-256 |
|---|---|
| Spanish original (v2 copy) | `aee2c87f6f631b35d1a18928c6e7028cf0ef839c349626f3d085be892b69aafe` |
| English translation (this version) | `e4598e4ffa2279cf681f6c8f5780f6fc3ab39c81067f41baff175f776347726f` |

The translation keeps every number, identifier and code block; only prose and
headings are in English and a header note explains the protected status.
The authorised snapshot correction (26 → 31, `D-15`) is the only content change
ever made to `06`.

## 6. Integrity checks run on this version

| Check | Result |
|---|---|
| Markdown files | 120 (+ the `VERSION` file) |
| Task files with all 15 sections | 83 of 83 |
| Duplicate task IDs | none (80 IDs: 79 executable + `8f`) |
| Every board ID has a file, every task file has a board row | yes |
| Dependency graph | no unknown IDs, no cycles |
| Wave order respects dependencies | 0 violations |
| BOM / CRLF / corrupted characters | none |
| Relative links to `.md` files | all resolve; the only unresolved mentions are patterns (`tareas/<phase>/<ID>.md`) and files that tasks will create outside the guide (`golden/MANIFEST.md`, `ci/README.md`, the builds-folder `INDEX.md`) |
| Spanish prose left | none detected (only the Spanish **identifiers and JSON keys** kept on purpose: `nombre`, `faces`, `spawns_ct`, `PKT_EVENTO`, `ArmaID`, …) |

## 7. Suggested first steps

1. Run `VER-01` first (creates `VERSION`, `GUIDE_VERSION`, `CHANGELOG.md` and the download script in the repo and initialises `C:\Users\A\Proyectos\openstrike-juego`).
2. Put a copy of this guide in `C:\Users\A\Proyectos\Openstrike\docs\guide\` (see `D-44`).
3. Answer `PD-1` and `PD-4` (two short questions) and authorise `M-0`.
4. Run `M-0`, then `M-1`, then `M-2` (these three decide the toolchain).
5. Decide `PD-3` when `M-9` is green. **Done 2026-12-08: authorised by the user (`D-49`).**

## 8. Changes of guide 3.1.0 (versioning and real paths)

- **Versioning system** (`10_VERSIONES.md`, `D-45`): `VERSION` in the guide, the repo
  and the builds folder; changelogs; compatibility rule; versioned build folders
  `v<game-version>_<date>_run-<id>` with a `BUILD.json` manifest. The repo and builds
  side is created by the new task `VER-01`.
- **Real paths everywhere:** the placeholders of 3.0.0 were replaced by the real
  Windows paths of the three folders (`...\openstrikeguia v2\PLAN_MAESTRO_ECC`,
  `...\Openstrike`, `...\openstrike-juego`). Inside bash blocks the forward-slash
  form is used.
- The guide folder is still named `openstrikeguia v2` although it holds guide 3.x. The
  name was **not** changed (it would break every path); the version is in `VERSION`.
- The automatic download of the build now goes through `scripts/download_build.sh`.
- Counts: 79 executable tasks, 95 units (`VER-01` added).
- The decision number for the pinned nightly moved from `D-45` to `D-46`.
