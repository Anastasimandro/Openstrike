# 8d — Inventory and weapon switching

## 1. Identification

- ID: `8d` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8d_inventario.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Manage the slot inventory (primary, secondary, knife, grenades, C4), weapon switching with a transition time, per-weapon ammo and its reflection in the HUD.

## 3. Context and initial state

- `8a` and `8c` left the table and the weapon state. There is no inventory or weapon switching.
- `8f` (drop/pick up) is deferred to v1.1 and is **not** part of this task.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\reload.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`

## 5. Dependencies

- `8a` ✅.
- `8c` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Slots: 1 primary, 2 secondary, 3 knife, 4 grenades, 5 C4.
- Switching with keys 1–5 and the mouse wheel.
- Per-weapon switch time; no firing during the transition.
- Independent ammo per weapon, kept when switching.
- Active weapon and ammo in `HudState`.
- Validation of an owned slot; no weapons are invented.
- A host-side validation API for the network.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\inventory.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs` (key/wheel mapping), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\inventory.rs`

## 8. Out of scope

- Drop/pick up weapons (`8f`, v1.1).
- Buying weapons (`10b`).
- Weapon models or animations.
- Network weapon switching (`13d-*`), except the planned validation API.
- Grenades as entities (`9a`).

## 9. Implementation plan

1. Define the slot model and the owned-weapon rules.
2. Implement switching with transition ticks and the validation API.
3. Connect the HUD fields and the input mapping.

## 10. Acceptance criteria

- [ ] You can switch between owned weapons with 1–5 and the wheel.
- [ ] No firing during the switch.
- [ ] The ammo of each weapon is kept.
- [ ] An empty slot equips nothing.
- [ ] The HUD shows the right weapon and ammo.
- [ ] The host can validate the switch (API ready).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc.

## 12. Risks and findings

- The switch time is not in `06` for all weapons; `// TUNING`.
- Do not implement drop/pickup for convenience: it is `8f` (v1.1).
- Avoid duplicating the weapon state between the HUD and the inventory.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

