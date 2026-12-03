# 10b — Economy and buying

## 1. Identification

- ID: `10b` · Phase 2 · Status: ⬜ pending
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

