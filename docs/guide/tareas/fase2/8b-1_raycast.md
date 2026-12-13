# 8b-1 — Bullet raycast

## 1. Identification

- ID: `8b-1` · Phase 2 · Status: ✅ done (repo `0.0.33`, guide 3.10.4)
- File: `tareas/fase2/8b-1_raycast.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement the bullet trace from the camera against geometry and players, returning impact, normal, distance and entity, without applying damage yet.

## 3. Context and initial state

- `ray_triangle` exists in the ported collision module (`M-5`) with the integrated broadphase. There is no shooting or player hitboxes. `8a` left the weapon table.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`

## 5. Dependencies

- `8a` ✅.
- `M-6` ✅ (Rust port of the legacy `5b`).
- `M-6` ✅ (Rust port of the legacy `3`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `raycast_bullet(origin, direction, max_dist, ignore_id, &mut RaycastHit) -> bool`.
- Intersection with map triangles (through the broadphase).
- Intersection with player hitboxes (standing/crouched box).
- Return the nearest hit and its kind (map/player); normal, distance and hit point.
- No damage, no effects, no sound.
- Unit tests with a wall, the floor and a player box.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\raycast.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\raycast.rs`

## 8. Out of scope

- Damage (`8b-2`), recoil/spread (`8b-3`).
- Material penetration; lag compensation; visual effects or sound.

## 9. Implementation plan

1. Read the collision API (`t` units, normal) and the player box sizes (72/36).
2. Implement the map hit through the broadphase `closest_hit`; add the player-box hit (slab test).
3. Return the nearest of both; write the tests.

## 10. Acceptance criteria

- [x] A ray against a wall returns the right point and normal.
      evidence: `a_ray_against_a_wall_returns_the_point_and_the_normal` — green (point `(100, 50, 0)`, normal `-X`, `t` 100).
- [x] A ray against the floor returns normal +Y.
      evidence: `a_ray_against_the_floor_returns_a_plus_y_normal` — green (normal `(0, 1, 0)`, `t` 100).
- [x] A ray against a player box returns the right id.
      evidence: `a_ray_against_a_player_box_returns_its_id` — green (`entity` 7, west face at 84 u).
- [x] The nearest hit is always chosen.
      evidence: `the_nearest_hit_is_always_chosen` — green (box 84 u before the wall at 200 u; box behind the wall loses to it).
- [x] No out-of-range reads with empty maps.
      evidence: `an_empty_map_is_a_miss_without_out_of_range_reads` — green (empty grid, empty list, NaN box); no `unsafe` and no indexing outside `get`.
- [x] No allocations (`no_alloc` test).
      evidence: `bullet_traces_do_not_allocate` — 1 000 traces, 0 allocations with the counting allocator; the whole `no_alloc` suite is unchanged and green.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.
      evidence: no `unsafe` (crate is `#![forbid(unsafe_code)]`); `cargo test -p openstrike-core` green (53 unit tests + every integration file, the 14 golden traces unchanged); `cargo clippy -p openstrike-core --all-targets -- -D warnings` clean; the CI verdict is the run recorded in §16.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; fuzz-free but property test: random rays equal brute-force triangle iteration.

## 12. Risks and findings

- Check whether `t` is in world units or normalised before using it.
- Hitboxes must match the crouch box (72/36 u).
- No `f64`; keep `f32` and an epsilon.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- **Status:** done. Repo `0.0.33`, guide 3.10.4.
- **Commit:** `d7b74e6` — `8b-1: bullet raycast (0.0.33)`.
- **CI:** run `48950495634` (`Rust CI`) on `d7b74e6` — **green in all 15 jobs** (fmt, clippy, Tests Linux/Windows, Miri, ASan, no-alloc, deny, fuzz-smoke, GL smoke, version-check, Windows 7 Build, Wine smoke, Legacy C Build, generate lockfile).
- **Files:**
  - `crates/openstrike-core/src/weapons/raycast.rs` (new: `raycast_bullet`, `PlayerBox`,
    `RaycastHit`, `RaycastKind`, `NO_ENTITY`, `NO_TRIANGLE`, `MAX_RAYCAST_TARGETS`, `HIT_TOLERANCE`,
    the private slab test `ray_box`, 3 unit tests and 1 doc example).
  - `crates/openstrike-core/src/weapons/mod.rs` (`pub mod raycast;` + its re-exports).
  - `crates/openstrike-core/tests/raycast.rs` (new: 9 tests).
  - bookkeeping: `VERSION` `0.0.33`, `Cargo.toml`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/VERSION`.
- **Tests:**
  - `cargo test -p openstrike-core` (pinned `nightly-2026-10-14`, target `x86_64-pc-windows-gnu`):
    green — 53 unit tests, and every integration file green (`collision`, `hull`, `penetration`,
    `physics` 12, `no_alloc`, `weapons_table` 7, `raycast` 9, …). The 14 golden traces and
    `EXPECTED_TRACE_HASH` are untouched.
  - `cargo clippy -p openstrike-core --all-targets -- -D warnings`: clean (only the pre-existing
    manifest notes for unused workspace entries).
  - The CI verdict is the authoritative one (`AGENTS.md` §6).
- **Findings:**
  - The card signature has no parameter for the player boxes, which the scope needs; the function
    takes `targets: &[PlayerBox]` after the broadphase. Recorded here instead of inventing a second
    entry point.
  - The tie rules are not in the card: the map wins a tie and two boxes resolve in slice order
    (documented in the module and in `03_CODIGO_MAP.md`), so the grid order can never change a shot.
  - The local MSVC linker is missing on this machine, so the local run used the GNU target of the
    same pinned toolchain; CI remains the only build authority for the Windows 7 artifact.
- **Not verified:** nothing is left open on this card; the new module is not called by the game yet
  (`main.rs` is outside §7), so no shot was seen in the window — the behaviour is proven by the
  headless tests only.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.33_2026-12-12_run-48950495634`
  (exe sha256 `122a6aba…3e49bd6c`, `BUILD.json` schema 1, guide 3.10.4).
- **Next:** `8b-2` (damage, `8b-1` ✅ and `8a` ✅) — not started.

