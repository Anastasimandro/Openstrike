# 16b-2 — Bot shooting

## 1. Identification

- ID: `16b-2` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/16b-2_bots_disparo.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Let bots aim and shoot using the same weapons, raycast and damage as the player, with reaction, accuracy and fire rate controlled by difficulty.

## 3. Context and initial state

- `16b-1` leaves vision; `8b-1`, `8b-2`, `8b-3` and `8d` leave weapons, damage and recoil. There is no bot shooting.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\vision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\`

## 5. Dependencies

- `16b-1` ✅.
- `8b-2` ✅.
- `8d` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Aiming at the target with a difficulty-dependent error.
- Reaction time before the first shot.
- Bursts and pauses according to the weapon.
- Use of the real `raycast` and `damage`, with no invented damage.
- Host validation if the bot lives on the host.
- Ammo consumption and reload.
- No grenades yet (they may be added in `16c` if applicable).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\combat.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_combat.rs`

## 8. Out of scope

- Cover (`16b-3`) and round behaviour (`16c`).
- Grenades and C4 (except a documented hook).
- Adaptive difficulty; lag compensation.

## 9. Implementation plan

1. Implement the aim-error model and the reaction timer with the deterministic PRNG.
2. Connect the weapon, raycast and damage functions.
3. Test difficulty parameters.

## 10. Acceptance criteria

- [ ] A bot sees and shoots a valid target.
- [ ] The first shot respects the reaction time.
- [ ] Ammo is consumed and the reload works.
- [ ] Damage is computed with the same functions as the player.
- [ ] A bot does not shoot through walls.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a deterministic duel simulation with a fixed seed has a stable outcome (hash).

## 12. Risks and findings

- Bots with perfect aim ruin the experience: use error and reaction.
- Without prediction, bots miss moving targets; make it a parameter.
- The cost of raycasts with 10 bots: measure.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

