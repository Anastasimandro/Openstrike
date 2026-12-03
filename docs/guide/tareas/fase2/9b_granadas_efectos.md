# 9b — Grenade effects

## 1. Identification

- ID: `9b` · Phase 2 · Status: ⬜ pending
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

