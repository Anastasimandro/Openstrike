# 9b — Grenade effects

## 1. Identification

- ID: `9b` · Phase 2 · Status: ✅ done
- File: `tareas/fase2/9b_granadas_efectos.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Apply the effects of the six grenades: HE damage, flash blindness, smoke, molotov/incendiary fire and decoy distraction, with fixed arrays and low cost.

## 3. Context and initial state

- `9a` simulates flight and bounce; `8e` applies damage and death. There are no grenade effects.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\grenades.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\health.rs`

## 5. Dependencies

- `9a` ✅.
- `8b-2` ✅.
- `8e` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- HE: damage in a radius with fall-off; values of `06` (radius/damage).
- Flash: blindness by angle and distance; bounded duration.
- Smoke: a volume for 18 s that blocks vision.
- Molotov/incendiary: a fire area and damage for 7 s.
- Decoy: sound/distraction for 15 s.
- Fixed arrays of active effects (documented maximum).
- Cheap rendering: no massive particles or post-processing.
- The host decides the effects that affect gameplay.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\grenade_effects.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\effects.rs` (new, simple visuals), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\grenade_effects.rs`

## 8. Out of scope

- Grenade physics (`9a`).
- Models, advanced particles or new shaders.
- Voice or radio (`17`).
- Changing `06` values.

## 9. Implementation plan

1. Define the effect structs and the fixed arrays.
2. Implement each effect as a pure function on the state with ticks.
3. Add the simple visuals and the host-side hooks.

## 10. Acceptance criteria

- [ ] HE damages and can kill; the damage falls with distance.
- [ ] Flash blinds more face-on and close; it recovers.
- [ ] Smoke lasts 18 s and blocks vision.
- [ ] Molotov/incendiary lasts 7 s and does damage.
- [ ] Decoy lasts 15 s and distracts.
- [ ] The fixed arrays and the FPS budget are not exceeded.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc; `gl-smoke` for the visuals.

## 12. Risks and findings

- Smoke blocking vision may need occlusion; in v1 a visual volume and a simple rule suffice, without expensive raycasts.
- Do not use unlimited CPU particles.
- Values not in `06` are marked `// TUNING`.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- **Status.** ✅ done (repo `0.0.41`, guide `3.10.12`).
- **Files.** `crates/openstrike-core/src/game/grenade_effects.rs` (new),
  `crates/openstrike-core/src/game/mod.rs` (module and re-exports),
  `crates/openstrike/src/renderer/effects.rs` (new, simple visuals),
  `crates/openstrike/src/renderer/mod.rs` (one line `pub mod effects;`, outside §7 of the
  card, as in `7b`/`7c-1`, recorded below),
  `crates/openstrike-core/tests/grenade_effects.rs` (new).
- **What was built.** `game::grenade_effects` with the six rows of `06` as constants (HE 350 /
  98, flash 500 / 3 s, smoke 144 / 18 s, fire 120 / 40 / 7 s, decoy 15 s), the pure
  `he_damage` (linear fall-off and armour through `8e::explosion_damage`), `fire_damage`,
  `flash_strength` (facing cosine × distance factor, 0 behind the viewer or past the radius,
  finite-safe) and `flash_ticks` (bounded to 3 s). `Smoke`, `Fire` and `Decoy` are `Copy` timed
  effects with `tick()`, `fraction()`, `pulsing()` and their queries (`blocks_segment`,
  `damage_to`, `audible_at`). `Blindness` fades linearly to 0. `GrenadeEffects` is four fixed
  arrays of 16 slots (`SMOKE_SLOTS`, `FIRE_SLOTS`, `DECOY_SLOTS`, `BLIND_SLOTS`) with
  `activate`, `flash`, `tick`, `blocks_vision` (sphere test, no raycast), `decoy_distracts`,
  `decoy_pulse` and `rejected_count`; a full table or a non-finite origin is refused and
  counted instead of silently dropped. `renderer/effects.rs` projects one translucent square
  per active smoke/fire/decoy with the frame camera and draws the full-screen blindness
  overlay in one `7a-2` batch (one draw call); `project_point` and `pixel_radius` are pure and
  tested. Nothing is `unsafe`, nothing allocates and no `f64` is used.
- **TUNING (card §12).** `FIRE_DAMAGE_INTERVAL_TICKS` 64 (one pulse per second, 7 pulses per
  lifetime), `DECOY_RADIUS` 1 024 u and `DECOY_SOUND_INTERVAL_TICKS` 16: `06` gives no fire
  rate and a decoy radius of 0. Recorded in `sistemas/05_ARMAS_GRANADAS.md` §8; no value of
  `06` changes.
- **Findings / deviations.** `pub mod effects;` in `app/src/renderer/mod.rs` is one line
  outside §7 (needed for the new `effects.rs` to compile, same pattern as `7b`/`7c-1`).
  `main.rs` is outside §7, so the demo loop does not call the table, apply effects to players
  or draw the layer yet; `gl_smoke.rs` is outside §7, so the GL smoke block was not extended
  (the visuals are covered by the three pure projection unit tests and the app crate check).
  The host decides detonation because `06` has no fuse row (finding of `9a`). The smoke vision
  rule is the sphere test the card allows in v1, without map occlusion.
- **Tests.** `cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test -p openstrike-core`:
  green, 95 unit tests plus every integration file (golden traces and `EXPECTED_TRACE_HASH`
  unchanged, `no_alloc` green). `core/tests/grenade_effects.rs` (7): HE fall-off, armour and
  kill; flash angle/distance and recovery; smoke 18 s and vision block; fire 7 s, 7 pulses and
  kill; decoy 15 s and distraction; fixed table caps and rejection counters; 1 000 ticks at
  **0** allocations. Plus 3 unit tests in `grenade_effects.rs` and 3 in `renderer/effects.rs`.
  `clippy -p openstrike-core --all-targets -- -D warnings` clean; `rustfmt --check` clean on
  the new files. On the local `x86_64-pc-windows-gnu` target the app crate `check --tests`
  passes (the 12 pre-existing clippy errors of `platform/sysinfo.rs` on the Windows-gnu host
  and the missing SDL2 link libraries kept the app clippy/test binary from running locally;
  CI runs them on Linux and Windows).
- **Criteria.**
  - [x] HE damages and can kill; the damage falls with distance — test
    `he_damages_with_fall_off_and_can_kill` (98 → 49 → 0 at 175/350 u; 2 HP then death).
  - [x] Flash blinds more face-on and close; it recovers — test
    `flash_blinds_by_angle_and_distance_and_recovers` (close > far > 0, 0 sideways/behind/at
    500 u, alpha and ticks reach 0).
  - [x] Smoke lasts 18 s and blocks vision — test `smoke_lasts_eighteen_seconds_and_blocks_vision`
    (active at tick 1151, gone at 1152; segment blocked, line above free).
  - [x] Molotov/incendiary lasts 7 s and does damage — test `fire_lasts_seven_seconds_and_damages`
    (40/20/0 at 0/60/120 u, 7 pulses, kill inside the area, gone after 448 ticks).
  - [x] Decoy lasts 15 s and distracts — test `decoy_lasts_fifteen_seconds_and_distracts`
    (inside/outside 1 024 u, sound pulse, gone after 960 ticks).
  - [x] Fixed arrays and FPS budget — tests `the_fixed_tables_are_bounded_and_count_rejections`
    (16 slots each, overflow rejected and counted) and `the_grenade_effects_allocate_nothing`;
    the renderer layer is one draw call (one `Draw2d` batch).
  - [x] Common Rust gates — CI run `49681335094` (below); `fmt`, `clippy`, `Tests (Linux)`,
    `Tests (Windows)`, `Miri`, `ASan`, `No allocation`, `GL smoke`, `Deny`, `Version check`,
    `Generate lockfile`, `Windows 7 Build`, `Wine Smoke Test`, `Fuzz smoke`, `Legacy C`.
    `core` has `#![forbid(unsafe_code)]`; `no_alloc` green.
- **First red run.** Run `49680444096` failed only `Tests (Linux)` and `ASan`: the new test
  `a_point_behind_the_camera_or_broken_is_not_projected` used z = -1000, which is still inside
  the 4096 far plane. Fixed in `2a298f1` (z = -5000); the rerun is green.
- **Commit.** `60ce2e3` (implementation) and `2a298f1` (test fix) on `main`.
- **CI.** Run `49681335094` on `2a298f1` is **green in all 15 jobs** (`Version check`, `Legacy C
  Build`, `Generate lockfile`, `ASan`, `Format (fmt)`, `Lint (clippy)`, `Tests (Linux)`,
  `Miri (UB check)`, `Fuzz smoke`, `Tests (Windows)`, `No allocation (release)`, `Deny`,
  `GL smoke (Mesa software)`, `Windows 7 Build`, `Wine Smoke Test`, `Summary`).
- **BUILD.** `C:/Users/A/Proyectos/openstrike-juego/v0.0.41_2026-12-16_run-49681335094`
- **Versions.** repo `0.0.40` → `0.0.41`, guide `3.10.11` → `3.10.12`.
- **Next on the board.** `7c-2` still needs `10a`; the first startable PENDING task in board
  order is `10a` (round phases and timer, needs `8e` ✅ and `M-4` ✅). Not started.

