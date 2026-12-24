# 8d — Inventory and weapon switching

## 1. Identification

- ID: `8d` · Phase 2 · Status: ✅ done (repo `0.0.37`, guide 3.10.9)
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

---

## 16. Result

```text
TASK: 8d — inventory and weapon switching
STATUS: ✅
COMMITS: 1e23d43 (code, version bump, docs) and 959b294 (Cargo.lock with 0.0.37).
CI: run 49177997680 on 959b294, all 15 jobs green (fmt, clippy, tests Linux/Windows, miri, asan,
  no-alloc, deny, fuzz-smoke, gl-smoke, version-check, win7-build, wine-smoke, Legacy C,
  lockfile). The first push (1e23d43) failed only `Generate lockfile`: Cargo.lock carried 0.0.36.
BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.37_2026-12-14_run-49177997680
WHAT WAS DONE: weapons/inventory.rs (Slot, Inventory, the switch transition, the ammo kept per
  weapon, the host API and write_hud); main.rs maps keys 1-5 and the mouse wheel.
FILES: crates/openstrike-core/src/weapons/inventory.rs (new),
  crates/openstrike-core/src/weapons/mod.rs (one module line + re-exports, outside §7),
  crates/openstrike-core/tests/inventory.rs (new),
  crates/openstrike/src/main.rs,
  C:/Users/A/Proyectos/Openstrike/VERSION, Cargo.toml, CHANGELOG.md
TESTS: core/tests/inventory.rs (10) and 9 unit tests in inventory.rs; the whole openstrike-core
  suite green on x86_64-pc-windows-gnu (75 unit + the integration files); clippy
  --all-targets -- -D warnings clean; cargo check -p openstrike --bins clean.
CRITERIA: [x] 1. switch with 1-5 and the wheel — `the_keys_one_to_five_select_the_five_slots`,
  `no_firing_during_the_switch`, `the_wheel_skips_the_empty_slots_and_wraps`;
  [x] 2. no firing during the switch — `no_firing_during_the_switch` (38 ticks);
  [x] 3. the ammo of each weapon is kept — `the_ammo_of_each_weapon_is_kept`;
  [x] 4. an empty slot equips nothing — `an_empty_slot_equips_nothing`;
  [x] 5. the HUD shows the weapon and the ammo — `the_hud_shows_the_weapon_in_hand_and_its_ammo`;
  [x] 6. the host can validate the switch — `the_host_can_validate_a_switch` and `equip`;
  [x] 7. the common gates — clippy, fmt, tests, 0 allocations; the Windows 7 job is left to CI.
FINDINGS: (1) `Reload::switch_to` of `8c` re-equips the weapon with the full row of `06`, so it
  would lose the ammo of the weapon that comes back. The inventory therefore keeps one `Reload`
  state per slot and changes the active one; `reload.rs` is outside §7 and is not touched.
  (2) `pub mod inventory;` and its re-exports in `weapons/mod.rs` are outside §7 (one line per
  module, as in `7b`, `7c-1`, `8a` and `8c`). (3) The demo loadout of `main.rs` (AK-47, Glock-18,
  knife) is a TUNING placeholder until `10b`; no value of `06` moves. (4) `cargo miri` was not run
  on the session machine (it builds a sysroot and did not finish in the time budget): CI is the
  verdict for Miri.
NOT VERIFIED: the game window was not opened on this machine (no working local link of the app
  crate: the checkout has no MSVC linker); CI and the downloaded build check the key mapping.
VERSIONS: guide 3.10.9 · repo 0.0.37 · builds-layout 1
NEXT: `8e` (health, death and respawn, needs `8b-2` ✅ and `M-4` ✅) — do not start it.
```

