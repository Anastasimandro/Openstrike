# 8e — Health, death and respawn

## 1. Identification

- ID: `8e` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8e_salud_muerte.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add health, armour, helmet, damage application, death state and respawn at the start of a round, with the host as the authority and without implementing the full spectator yet.

## 3. Context and initial state

- `8b-2` computes damage; `M-4` has spawns; `8d` has the inventory. There is no HP, death or respawn.
- `10a` (rounds) does not exist yet; respawn is exposed as a function for `10a` to call.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\damage.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\zones.rs`

## 5. Dependencies

- `8b-2` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Health` with `hp` (0–100), `armour` (0–100) and `helmet`.
- `apply_damage(player, damage, zone)` with death at 0.
- Fall and explosion damage as functions prepared for `9b`/`10c`.
- A `dead` state that blocks movement, firing and buying.
- `respawn(player)` at the team spawn, HP/armour according to the rule.
- The host decides the death; the client only shows it.
- HP/armour HUD fields and the damage flash.
- An API so that `15` (spectator) can detect the dead player.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\health.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\health.rs`

## 8. Out of scope

- The full spectator (`15`).
- Rounds and economy (`10a`/`10b`).
- Revival or medkits; death models or ragdolls.
- Changing the values of `06`.

## 9. Implementation plan

1. Define `Health` and the armour absorption rule.
2. Implement damage application, death and respawn.
3. Connect the HUD fields; write the tests.

## 10. Acceptance criteria

- [ ] HP drops with damage and at 0 the player is dead.
- [ ] Armour absorbs according to the rule and is consumed.
- [ ] A dead player does not move, shoot or buy.
- [ ] Respawn places the player at the right spawn and restores HP/armour.
- [ ] The HUD reflects HP/armour.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc.

## 12. Risks and findings

- The initial HP and armour must be confirmed in `06`; if absent, use 100/100 as a documented base value.
- Do not implement automatic respawn by time if `10a` does not define it.
- In the network the client does not decide deaths.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

