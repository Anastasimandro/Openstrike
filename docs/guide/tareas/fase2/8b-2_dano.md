# 8b-2 — Damage

## 1. Identification

- ID: `8b-2` · Phase 2 · Status: ⬜ pending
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

- [ ] Head > body > legs for the same weapon and distance.
- [ ] Damage decreases with distance when the weapon defines it.
- [ ] Armour reduces damage and the durability use is defined.
- [ ] The function is pure and deterministic; no `f64`, no randomness.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

