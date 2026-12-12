# 8b-3 — Recoil and spread

## 1. Identification

- ID: `8b-3` · Phase 2 · Status: ✅ done (repo `0.0.35`, 2026-12-12)
- File: `tareas/fase2/8b-3_recoil_spread.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement recoil and spread patterns per weapon, reproducible and learnable, with an accurate first shot and scaling by movement, crouching and fire rate, with no non-deterministic randomness in the authoritative simulation.

## 3. Context and initial state

- `8a` has the table, `8b-1` the raycast and `8b-2` the damage. There is no recoil or spread. The client may display the pattern, but the host validates.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\raycast.rs`

## 5. Dependencies

- `8b-2` ✅.
- `8a` ✅.
- `8b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Per-weapon recoil pattern: a fixed array of `yaw`/`pitch` increments.
- The first shot of a burst is accurate.
- Base spread, by movement, by air, by crouching and by previous shots.
- Pattern recovery when firing stops.
- Deterministic PRNG (xorshift32) seeded with `server_tick ^ player_id`; never a general-purpose RNG crate.
- `shot_direction(...)` returns the final direction.
- Reproducibility tests: the same seed gives the same direction.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\recoil.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\recoil.rs`

## 8. Out of scope

- Damage (`8b-2`) or raycast (`8b-1`).
- Lag compensation; network recoil prediction (`13c-*`).
- Changing a weapon's pattern without data and a decision.

## 9. Implementation plan

1. Define the pattern arrays and the spread model with named constants.
2. Implement the PRNG and `shot_direction`.
3. Write the tests.

## 10. Acceptance criteria

- [ ] The first shot is accurate; automatic fire scales.
- [ ] The pattern is reproducible with the same seed.
- [ ] Moving or being airborne raises the spread; crouching lowers it.
- [ ] The pattern recovers after firing stops.
- [ ] No `rand` crate and no `f64`; no allocations.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; cross-platform hash of a 1,000-shot sequence (H-19).

## 12. Risks and findings

- The patterns are not in `06`; mark them `// TUNING` until validated at runtime.
- Client randomness cannot decide the impact; only the host.
- A badly seeded PRNG produces repeated patterns between players; include the id.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.


---

## 16. Result

```text
RESULT 8b-3 — done
COMMITS 2507276 (repo code + version)   ·   CI run 48961226467 on 2507276: green in all 15 jobs
FILES   crates/openstrike-core/src/weapons/recoil.rs (new)
        crates/openstrike-core/tests/recoil.rs (new)
        crates/openstrike-core/src/weapons/mod.rs (one `pub mod recoil;` plus the re-exports)
        VERSION, GUIDE_VERSION, Cargo.toml, CHANGELOG.md, docs/guide/VERSION
TESTS   core/tests/recoil.rs (11) and 5 unit tests in recoil.rs;
        local `cargo test -p openstrike-core` (x86_64-pc-windows-gnu, pinned
        nightly-2026-10-14): 61 unit + 12 integration files green, golden traces
        unchanged; `clippy --all-targets -- -D warnings` clean; `rustfmt --check`
        clean on both new files; CI covers Miri, Linux, Windows 7 and the
        import gate.
BUILD   C:/Users/A/Proyectos/openstrike-juego/v0.0.35_2026-12-12_run-48961226467
```

Criteria, one by one:

```text
[x] 1. The first shot is accurate; automatic fire scales.
        evidence: pattern step 0 is (0,0) for every weapon; tests
        `the_first_shot_is_accurate` (offset <= base spread, <= 2°) and
        `automatic_fire_scales_with_the_burst` (ten AK shots climb > 4°) — green,
        CI run 48961226467 (Tests Linux + Windows).
[x] 2. The pattern is reproducible with the same seed.
        evidence: `the_same_seed_gives_the_same_direction` compares the bits for
        every weapon and 8 steps; `different_players_get_different_cones` shows
        the seed mix — green.
[x] 3. Moving or being airborne raises the spread; crouching lowers it.
        evidence: `movement_air_and_crouch_change_the_spread` (still < walking <
        running, cap at 10 000 u/s, crouch = 0.75 × the cone, air adds 5° and the
        full speed term) — green.
[x] 4. The pattern recovers after firing stops.
        evidence: `the_pattern_recovers_after_firing_stops` (burst 7 after 31 idle
        ticks, 0 after 32; the recovered first shot is <= 2° off; `reseed` also
        clears it) — green.
[x] 5. No `rand` crate, no `f64`, no allocations.
        evidence: the module imports only `core::math` and the weapon table; the
        test crate counts 1 000 shots at 0 allocations (`shots_do_not_allocate`);
        no `f64` anywhere in the two files.
[x] 6. Common Rust gates.
        evidence: local clippy `-D warnings` and the whole core suite green;
        CI run 48961226467 green in fmt, clippy, test-linux, test-windows, miri,
        asan, no-alloc, deny, fuzz-smoke, gl-smoke, version-check, legacy-c,
        win7-build, wine-smoke and summary. `#![forbid(unsafe_code)]` untouched;
        `no_alloc` unchanged and green (the module adds no per-tick code).
```

Findings and deviations:

- **Deviation (card §6).** The card asks for "a fixed array of `yaw`/`pitch` increments".
  The arrays hold the increment of each shot and `RecoilPattern::step(k)` sums the
  increments `0..=k`. Storing the total offset of every shot instead made the
  pattern a per-shot kick that never climbs, so the burst would not scale.
  Agreement with the card: the array is still the precomputed, learnable pattern
  and step 0 is still the accurate first shot.
- **Out of scope, for the caller.** `main.rs` is not in §7, so the game still has no
  shot: `8b-3` exposes `Recoil` and `shot_direction` for the shot path of `8c`/`8e`
  and the network of `13c-*`.
- The per-weapon patterns, the base spreads and the scale factors are TUNING
  values (recorded in `sistemas/05_ARMAS_GRANADAS.md` §5). No value of `06` moved.
- The spread reference is a local constant (`SPEED_SPREAD_REFERENCE` 250 u/s) that
  repeats `SPEED_RUN` of `physics::pmove`; importing it would couple the weapon
  module to the physics module for one number.
