# 8b-2 — Damage

## 1. Identification

- ID: `8b-2` · Phase 2 · Status: ✅ done (repo `0.0.34`, 2026-12-12) — see §16
- File: `tareas/fase2/8b-2_dano.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Compute the damage of an impact from weapon, zone, distance, penetration and armour, as a pure function that `8e` will apply to the player.

## 3. Context and initial state

- `8b-1` returns the impact and the player id; `8a` has the weapon table. There is no health or death (`8e`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`

## 5. Dependencies

- `8b-1` ✅.
- `8a` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `calculate(weapon, zone, distance, armour, helmet) -> DamageResult`.
- Zones: head, body, legs.
- Zone multipliers (head ≈ 4× body as the reference of `06`; the exact value is checked before fixing it).
- Per-weapon distance fall-off.
- Penetration 1–3 by weapon and material (no passing through players in v1).
- Armour and helmet reduce damage following documented rules.
- The function modifies no state and returns final damage and flags; explicit rounding to integer HP.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\damage.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\damage.rs`

## 8. Out of scope

- Applying HP, death or respawn (`8e`); grenades (`9b`).
- Lag compensation; blood decals or effects.
- Changing `06` values without evidence.

## 9. Implementation plan

1. Read the table and the damage rules of the system document.
2. Implement the pure function with the documented rounding.
3. Write the tests per zone, distance, armour and helmet.

## 10. Acceptance criteria

- [x] Head > body > legs for the same weapon and distance.
- [x] Damage decreases with distance when the weapon defines it.
- [x] Armour reduces damage and the durability use is defined.
- [x] The function is pure and deterministic; no `f64`, no randomness.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc.

## 12. Risks and findings

- The exact head multiplier must be checked; `06` only gives the base.
- Do not confuse damage with HP: `8e` applies it and checks death.
- Wall penetration is not implemented in v1; document it.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`: record the chosen multipliers.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

```text
RESULT   8b-2 — done
COMMITS  9b0fde1 (the rule and its tests) · 8cbbf2d (the fall-off without platform maths)
CI       run 48957318545 on 8cbbf2d: green in all 15 jobs (fmt, clippy, tests Linux/Windows,
         miri, asan, no-alloc, deny, fuzz-smoke, gl-smoke, version-check, legacy-c,
         win7-build, wine-smoke, summary)
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.34_2026-12-12_run-48957318545
FILES    core/src/weapons/damage.rs (new)
         core/tests/damage.rs (new)
         core/src/weapons/mod.rs (the `pub mod damage;` line and its re-exports — outside §7, one
         line per module like `7b`/`7c-1`)
         repo: VERSION, Cargo.toml, CHANGELOG.md, GUIDE_VERSION, docs/guide/VERSION
         guide: 02_TAREAS.md, 03_CODIGO_MAP.md, sistemas/05_ARMAS_GRANADAS.md, VERSION, CHANGELOG.md
TESTS    cargo test -p openstrike-core --test damage   → 14 passed
         cargo test -p openstrike-core --lib weapons::damage → 3 passed
         cargo test -p openstrike-core (whole suite)      → 56 unit + 12 integration files green
         cargo test -p openstrike-core --test no_alloc   → 7 passed
         cargo test -p openstrike-core --doc             → the `calculate` example passes
         cargo clippy -p openstrike-core --all-targets -- -D warnings → clean
         mutation check: ARMOUR_COST_SCALE 0.5 → 1.0 fails three armour tests, then restored
CRITERIA
 [x] Head > body > legs for the same weapon and distance
     evidence: `head_beats_body_beats_legs` (six weapons) — green
 [x] Damage decreases with distance when the weapon defines it
     evidence: `damage_falls_with_distance` (200/500/1 000/2 000/4 000 u) and the knife that does
     not fall off — green; unit test `only_the_firearms_lose_damage_with_distance`
 [x] Armour reduces damage and the durability use is defined
     evidence: `armour_reduces_damage_and_is_consumed` (36 → 25 HP, 11 absorbed, 6 armour),
     `a_low_armour_absorbs_what_it_has_and_breaks` (armour 1 pays 2 and breaks) and
     `the_helmet_is_what_protects_the_head`
 [x] The function is pure and deterministic; no `f64`, no randomness
     evidence: `the_same_hit_always_gives_the_same_damage`; no `f64`, no `rand`, no state;
     `damage_calculations_do_not_allocate` (1 000 hits, 0 allocations)
 [x] Common Rust gates
     evidence: CI run 48957318545, all 15 jobs green (Miri, no-alloc, win7-build included);
     `#![forbid(unsafe_code)]` untouched in the core crate
FINDINGS
 - The first CI run (48956101883) was red in `Miri (UB check)` only: `libm::powf` is inline
   assembly on x86, the same reason `math::sqrt` wraps `f32::sqrt`. The fall-off is now the whole
   power of every completed 500 u step plus a straight line inside it.
 - The curves (range modifier per category, `armour_ratio` by penetration, `ARMOUR_COST_SCALE`)
   are TUNING values: `06` fixes the base damage only and leaves this rule to `8b-2`. They are
   recorded in `sistemas/05_ARMAS_GRANADAS.md` §4; no value of `06` changed.
 - A comment in `table.rs` says the knife damage is decided by a backstab of `8b-2`; the scope of
   this card is the three zones only, so the backstab stays out. It belongs to a later decision.
NOT VERIFIED
 - Nothing in the game loop: `main.rs` is outside §7, so no shot calls `calculate` yet.
NEXT     `8b-3` (recoil and spread) — not started.
```

