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

## 16. Result (2026-12-14)

- Status: ✅ done. Repo `0.0.38`, guide `3.10.10`.
- Files: `crates/openstrike-core/src/game/health.rs` (new), `crates/openstrike-core/src/game/mod.rs` (new), `crates/openstrike-core/src/hud_state.rs` (docs of `hp` and `stub`), `crates/openstrike-core/tests/health.rs` (new), `crates/openstrike-core/src/lib.rs` (`pub mod game;`, outside §7, one line), repository `VERSION`/`Cargo.toml`/`CHANGELOG.md`/`GUIDE_VERSION`.
- Implementation: `Health` (4 B `Copy`: hp, armour, helmet, dead), `apply_damage(&DamageResult) -> bool`, `take_damage(u16) -> bool`, `apply_damage_with_hud`, `write_hud`, `can_move`/`can_fire`/`can_buy`, `is_dead`/`is_alive`, `respawn`/`respawn_with` on the spawns of `M-4`, `Team`, `fall_damage`, `explosion_damage`.
- TUNING: `HEALTH_MAX` 100 (base value named by §12 of this card), `FALL_SAFE_SPEED` 580, `FALL_DAMAGE_SPAN` 400, `EXPLOSION_ARMOUR_RATIO` 0.50; no value of `06` changes. Recorded in `sistemas/05_ARMAS_GRANADAS.md` §7.
- Tests: `core/tests/health.rs` (8) and 8 unit tests in `health.rs`. Local: `cargo clippy -p openstrike-core --all-targets -- -D warnings` clean and `cargo test -p openstrike-core` green on `x86_64-pc-windows-gnu` of `nightly-2026-10-14` (83 unit tests plus every integration file, golden traces unchanged). Miri was not run locally (the local toolchain asked to install `rust-src`); the `miri` CI job is the verdict.
- Criteria:
  - [x] HP drops with damage and 0 is death — `hp_drops_with_damage_and_zero_kills`.
  - [x] Armour absorbs per the rule and is consumed — `armour_absorbs_and_is_consumed` (AK 36 → 25 HP, armour 94).
  - [x] A dead player does not move, shoot or buy — `a_dead_player_does_not_move_shoot_or_buy`.
  - [x] Respawn on the right spawn with HP/armour — `respawn_uses_the_spawn_of_the_team_and_restores_the_rule_values`.
  - [x] The HUD reflects HP/armour (and the flash) — `the_hud_reflects_hp_and_armour`, unit `the_bar_writes_its_scale_into_the_hud`.
  - [x] Common gates: no `unsafe` (the crate has `#![forbid(unsafe_code)]`), `no_alloc` unchanged and green, clippy clean, tests green locally; Linux/Windows CI, Miri and `win7-build` are reported below after the push.
- Findings: `main.rs` is not in §7, so the demo loop still draws `HudState::stub()` and nothing kills a player in the game yet; the fall speed is not wired into the physics (`13b-2`), and the respawn timer belongs to `10a`. `Cargo.lock` needs the `0.0.38` bump in the same commit (the `8d` run failed on exactly that).
- CI: run `49186376122` on `b834a83`, green in all 15 jobs (`fmt`, `clippy`, tests Linux and Windows, `miri`, `asan`, `no-alloc`, `deny`, `fuzz-smoke`, `gl-smoke`, `version-check`, `win7-build`, `wine-smoke`, Legacy C, lockfile). Miri ran on CI only.
- BUILD: `C:\Users\A\Proyectos\openstrike-juego\v0.0.38_2026-12-14_run-49186376122` (`exe` sha256 `986000e66aee47410d2c9fc58cec68188833a7b352508f911b8ab351ffdf75f3`).

