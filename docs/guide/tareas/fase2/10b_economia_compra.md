# 10b — Economy and buying

## 1. Identification

- ID: `10b` · Phase 2 · Status: ✅ done
- File: `tareas/fase2/10b_economia_compra.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement per-player money, round bonuses, the clamp at the maximum and buying weapons/equipment inside the right zone and phase.

## 3. Context and initial state

- `10a` left the round phases; `8d` left the inventory and slots. There is no economy or buy menu.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\inventory.rs`

## 5. Dependencies

- `10a` ✅.
- `8d` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Starting money **$800**, maximum **$16,000**.
- Win bonus **$3,250**.
- Scaled loss bonus **$1,400 → $1,900 → $2,400 → $2,900 → $3,400**.
- Weapon kill **$300**; knife kill **$1,500**; plant **$300**.
- Clamp when giving money; never negative.
- Buying only in the buy zone and the buy phase.
- Categories: pistols, SMGs, rifles, shotguns, LMGs, equipment.
- Validation of money and slot; the host is authoritative.
- A simple buy menu over the HUD.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\economy.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\buy_menu.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\economy.rs`

## 8. Out of scope

- Rounds (`10a`) and the C4 (`10c`).
- Inventory (`8d`), except consuming it.
- Weapon models or animations.
- Economy networking (`13d-*`), except the API.
- Changing the figures of `06`.

## 9. Implementation plan

1. Implement the money rules and the clamp as pure functions.
2. Implement the purchase validation against zone, phase, money and slot.
3. Add the minimal menu.

## 10. Acceptance criteria

- [ ] The balance never exceeds $16,000 or drops below $0.
- [ ] Win/loss bonuses match `06`.
- [ ] Kill and plant add the stated amounts.
- [ ] You cannot buy outside the zone/phase.
- [ ] You cannot buy without money or slot.
- [ ] The menu shows the right prices.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc; the constants are compared with `06` in a test.

## 12. Risks and findings

- Do not duplicate prices: they come from the weapon table.
- The client cannot assign itself money or weapons.
- If `10a` does not exist, the task does not start.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/06_RONDAS_ECONOMIA_C4.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- Commit: `a9c690b` (repo `0.0.44`; task commit `fd46257`, fixes `11a996f`, `5f11e55`, `d9df1d7`).
- CI run: `49771471217` (green in all 16 jobs: `fmt`, `clippy`, tests on Linux and Windows, Miri, fuzz smoke, Windows 7 build, Wine smoke, GL smoke, ASan, no-allocation, version check, deny).
- Files: `crates/openstrike-core/src/game/economy.rs` (new), `crates/openstrike-core/src/game/mod.rs`, `crates/openstrike/src/renderer/buy_menu.rs` (new), `crates/openstrike-core/tests/economy.rs` (new), `crates/openstrike/src/renderer/mod.rs` (`pub mod buy_menu;`, one line outside §7 as in `7b`/`9b`), repository bookkeeping (`VERSION`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/`).
- Tests: `core/tests/economy.rs` (9), unit tests in `economy.rs` (6) and `buy_menu.rs` (5); `cargo test -p openstrike-core` on Linux and Windows, Miri, `no_alloc` and the Windows 7 build run in CI.
- Local check: the pinned toolchain on this machine has no MSVC linker (`link.exe` resolves to the Git utility), so the cargo build scripts could not link locally; the source was formatted with `rustfmt --edition 2021` and the verdict is the CI run.
- Findings: `main.rs` is outside §7, so the demo loop does not open the buy menu or feed the economy yet; equipment prices are not in `06` and are TUNING values recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md` §10; `pub mod buy_menu;` in `app/src/renderer/mod.rs` is one line outside §7.
- Criteria:
  - [x] The balance never exceeds $16,000 or drops below $0 — `the_balance_clamps_at_both_ends`, `the_balance_never_exceeds_the_max_or_drops_below_zero`.
  - [x] Win/loss bonuses match `06` — `the_constants_match_the_reference`, `the_values_match_section_06`, `the_win_and_loss_bonuses_match_section_06`.
  - [x] Kill and plant add the stated amounts — `kills_and_plants_add_the_stated_amounts`.
  - [x] You cannot buy outside the zone/phase — `you_cannot_buy_outside_the_zone_or_the_phase`, `buying_checks_phase_zone_slot_and_money`.
  - [x] You cannot buy without money or slot — `you_cannot_buy_without_money_or_a_slot`, `buy_weapon_uses_the_inventory_and_the_table_price`.
  - [x] The menu shows the right prices — `the_menu_shows_the_table_prices`, `prices_come_from_the_weapon_table_and_no_other_list`, `every_category_fits_the_panel_with_the_rifles_full`.
  - [x] Common Rust gates — CI run `49771471217` is green in all 16 jobs (`fmt`, `clippy -D warnings`, tests on Linux and Windows, Miri, `no_alloc`, Windows 7 build with the import gate and Wine smoke). No `unsafe` was added to `openstrike-core`. Local cargo could not link the build scripts without the MSVC linker, so CI is the verdict.
- BUILD: `C:\Users\A\Proyectos\openstrike-juego\v0.0.44_2026-12-16_run-49771471217`

