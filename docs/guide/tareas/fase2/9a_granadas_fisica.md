# 9a — Grenade physics

## 1. Identification

- ID: `9a` · Phase 2 · Status: ✅ done (2026-12-15, repo `0.0.40`)
- File: `tareas/fase2/9a_granadas_fisica.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Simulate the flight and bounce of the six grenades with reduced gravity and a bounce coefficient, in a fixed array, without effects or damage yet.

## 3. Context and initial state

- `M-5`/`M-6` left map collision and ramps. There is no grenade entity. `06` defines gravity 0.5× and bounce 0.45.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`

## 5. Dependencies

- `M-6` ✅ (Rust port of the legacy `5b`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Grenade` with position, velocity, type, timer and state.
- A fixed array of 16 active grenades.
- Gravity `SV_GRAVITY * 0.5` and bounce 0.45, according to `06`.
- Map collision reusing the collision module and the broadphase.
- Six types: HE, flash, smoke, molotov, incendiary, decoy.
- Throw from the camera with an initial direction/velocity.
- Physics tick at 64 Hz.
- No damage, smoke, flash or sound.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\grenades.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\grenades_physics.rs`

## 8. Out of scope

- Effects and damage (`9b`).
- Grenade inventory (`8d`).
- Network prediction (`13c-*`).
- Models or animations; changing `06` values.

## 9. Implementation plan

1. Read the collision API (ray/normal).
2. Implement the integration step with the exact pattern of `06` (half gravity, reflect, scale 0.45).
3. Add the rest threshold and the fixed array.

## 10. Acceptance criteria

- [ ] The grenade follows a parabola with half gravity.
- [ ] It bounces with 0.45 and comes to rest reasonably.
- [ ] It does not pass through walls or the floor.
- [ ] The array never exceeds 16 active; the oldest is recycled or the throw is rejected (documented).
- [ ] No allocations per tick.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; cross-platform hash of a trajectory (H-19); no-alloc.

## 12. Risks and findings

- Integration with a fixed `dt` must be stable; never use the frame delta.
- A bounce with almost-zero velocity can vibrate; apply a threshold.
- Effects are not implemented here; `9b` consumes them.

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

- **Files.** `crates/openstrike-core/src/game/grenades.rs` (new),
  `crates/openstrike-core/src/game/mod.rs` (module and re-exports),
  `crates/openstrike-core/tests/grenades_physics.rs` (new).
- **What was built.** `GrenadeKind` (the six rows of `06` with `duracion_s`
  0/3/18/7/7/15), `GrenadeState` (`Flying`, `Resting`), `Grenade` (`position`,
  `velocity`, `kind`, `state`, `timer_ticks`, `Copy`) and `Grenades`, a fixed
  `[Option<Grenade>; GRENADE_SLOTS]` table of 16 with `throw`,
  `throw_from_camera`, `tick`, `remove`, `clear` and the counters `thrown` and
  `rejected`. `Grenade::tick` is the pattern of `06` operation by operation:
  half gravity (`SV_GRAVITY · 0.5`) on `TICK_DT`, the segment of the tick swept
  with `collision::closest_hit`, then a reflection on the face normal scaled by
  `BOUNCE_COEFFICIENT` 0.45 with the position unchanged (the `else` branch of
  `06` is the only place that moves the grenade).
- **Decision (card §10, item 4).** A full table **rejects** the 17th throw and
  counts it in `rejected_count`, instead of recycling the oldest: recycling
  would take a live grenade away from the player who threw it. The card allows
  either and asks for the choice to be documented.
- **Finding (`06` has no fuse).** `06` gives `GRANADA_HE` a `duracion_s` of 0,
  which cannot be a fuse, and it has no fuse row. `9a` therefore implements no
  fuse: `timer_ticks` is the effect lifetime of `06` that `9b` reads, and when
  the effect starts stays with `9b`. No value of `06` was invented.
- **TUNING.** `REST_SPEED` 30 u/s (the rest threshold), `THROW_SPEED` 750 u/s
  and `THROW_FORWARD_OFFSET` 16 u; recorded in `sistemas/05_ARMAS_GRANADAS.md` §8.
- **Tests.** `cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test -p
  openstrike-core --locked`: green, 91 unit tests plus every integration file.
  The new file `core/tests/grenades_physics.rs` (10 tests): the half-gravity
  parabola tick by tick against the explicit-Euler formula, the 0.45 ratio of
  every bounce, the rest state that keeps its position, a 6 000 u/s fall that
  never goes below the floor, a 6 000 u/s throw that never crosses the wall, a
  throw inside a closed box, the 16-slot cap with the freed slot, the six kinds
  with one trajectory, the `H-19` hash of a 512-tick trajectory
  (`1_030_839_618_050_519_675`) and 16 grenades × 1 000 ticks at **0**
  allocations. Plus 8 unit tests in `grenades.rs` (the durations of `06`, the
  half gravity, the 0.45 ratio, the rest state, a `NaN` grenade, the rejection,
  the camera throw and the timer). Golden traces and `EXPECTED_TRACE_HASH` are
  unchanged; `no_alloc` is unchanged because no per-tick code was added to an
  existing loop.
- **Local gates.** `clippy --all-targets -- -D warnings` clean on
  `x86_64-pc-windows-gnu`; `rustfmt --check` clean on the two files. The
  workspace `cargo fmt --all -- --check` reports a pre-existing diff in
  `crates/openstrike/tests/audio_dummy.rs` (not this task's file, unchanged from
  `HEAD`); CI reformats before checking, so it does not turn the job red.
- **Findings.** `main.rs` is outside §7, so the demo loop has no throw key and
  no renderer for the grenade; `9b`/`13b-2` wire the throw. The grenade is a
  point for the map query (no radius), which is enough for the flight of `06`
  and keeps the 16-grenade tick cheap on the target hardware.
- **Commit.** `4a99f72` on `main`.
- **CI.** Run `49433386622` is **green in all 15 jobs** (`fmt`, `clippy`, `Tests (Linux)`,
  `Tests (Windows)`, `Miri (UB check)`, `ASan`, `No allocation (release)`, `Deny`,
  `Fuzz smoke`, `GL smoke`, `Version check`, `Generate lockfile`, `Windows 7 Build`,
  `Wine Smoke Test`, `Legacy C Build`). Both test jobs printed the same `H-19` hash,
  so the trajectory is bit-identical on Windows and Linux.
- **BUILD.** `C:/Users/A/Proyectos/openstrike-juego/v0.0.40_2026-12-15_run-49433386622`.
- **Versions.** repo `0.0.39` → `0.0.40`, guide `3.10.10` → `3.10.11`.
- **Next on the board.** `9b` (grenade effects, needs `9a` ✅, `8b-2` ✅ and `8e` ✅).
  Not started.

