# 8a — Weapon table

## 1. Identification

- ID: `8a` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8a_tabla_armas.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Create the single weapon table with every entry of `WeaponId` from `06_REFERENCIA_GAME.md`, its per-weapon data and a lookup API, without duplicating values in other modules.

## 3. Context and initial state

- `06` defines `ArmaID`, `DatosArma` and five verified rows (AK-47, M4A4, AWP, Desert Eagle, Glock-18). There is no weapons module and no complete table.
- The `06` enum contains **31 firearms** (7 pistols + 7 SMGs + 11 rifles + 4 shotguns + 2 LMGs) **plus the knife** = **32 weapons**; the C4 is objective equipment, not a weapon. The "30 weapons" figure of the original scope is not used as a specification: **no entry is removed** and the discrepancy is recorded in `07_DECISIONES.md` (`D-31`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`

## 5. Dependencies

- `06_REFERENCIA_GAME.md` (read-only reference).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`: `WeaponId` (enum with a final `COUNT`), `WeaponData` aligned with `06`, the constant array `WEAPONS: [WeaponData; WeaponId::COUNT]` with name, price, damage, fire rate, penetration, magazine, reserve, speed multiplier and category.
- `weapon_data(id)`, `weapon_name(id)`, `weapon_price(id)`; out-of-range ids return `None` (never invalid memory).
- The five verified rows copied literally from `06`; the remaining rows from coherent public data with a `// TUNING` comment.
- A compile-time size check of `WeaponData` where feasible.
- No duplicate table in the HUD, bots or the network.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\weapons_table.rs`

## 8. Out of scope

- Shooting, raycast or damage (`8b-*`); recoil/spread (`8b-3`); inventory (`8d`).
- Changing values of `06`.
- Models or weapon sounds.

## 9. Implementation plan

1. Read the enum and the verified rows of `06`.
2. Write the table in enum order; add the lookup API.
3. Write the tests.

## 10. Acceptance criteria

- [ ] `WeaponId::COUNT` matches the `06` enum (33 entries including the C4).
- [ ] All 33 entries have a name and a category.
- [ ] The five verified rows equal `06` literally (a test compares them).
- [ ] No values are duplicated in other modules.
- [ ] `weapon_data` rejects out-of-range ids safely.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` (Linux + Windows); Miri.

## 12. Risks and findings

- **30 vs 31 discrepancy:** document it; do not delete the P2000 or any weapon to match. If the user confirms an entry is not part of v1, it is removed by an express decision.
- Unverified values are provisional tuning; do not present them as exact.
- `COUNT` must be the last variant, not a magic number.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `07_DECISIONES.md`: nothing new (`D-31` already records it).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

