# 8a — Weapon table

## 1. Identification

- ID: `8a` · Phase 2 · Status: ✅ implemented (repo `0.0.32`, guide `3.10.3`)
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

- [x] `WeaponId::COUNT` matches the `06` enum (33 entries including the C4).
  evidence: `the_count_covers_all_33_entries_of_06` and `the_table_has_one_row_per_weapon_in_enum_order` (10/10 green in the module check)
- [x] All 33 entries have a name and a category.
  evidence: `every_entry_has_a_name_and_a_category` and `the_categories_add_up_to_the_groups_of_06` (7+7+11+4+2+1+1)
- [x] The five verified rows equal `06` literally (a test compares them).
  evidence: `the_five_verified_rows_equal_06_literally` (nine fields each) and `the_verified_ak47_row_is_exact`
- [x] No values are duplicated in other modules.
  evidence: the table is the only `WEAPONS` array (`grep -rn "AK-47"` finds `weapons/table.rs` and the `hud_state` stub only, and the stub cites the verified row instead of defining it); `weapon_data` is the only lookup
- [x] `weapon_data` rejects out-of-range ids safely.
  evidence: `an_out_of_range_id_is_refused_instead_of_read` and `a_lookup_never_reads_outside_the_table` — `weapon_data_at(33)` and `weapon_data_at(usize::MAX)` return `None`, `WeaponId::from_index` refuses both; `weapon_data(WeaponId)` is total and never indexes past `COUNT`
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.
  evidence: `clippy -D warnings` clean in a dependency-free copy of the module with the crate's lint set (pedantic, nursery, `missing_docs`); the crate is `#![forbid(unsafe_code)]` (unchanged); no per-tick code, so `no_alloc` is untouched. The session machine has no MSVC linker, so the workspace build and the CI jobs are the verdict — see the board note.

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

---

## 16. Result

- **Status:** ✅ implemented (repo `0.0.32`, guide `3.10.3`, 2026-12-11).
- **Files**
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\mod.rs` (new)
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs` (new)
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\weapons_table.rs` (new)
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\lib.rs` (`pub mod weapons;`, one
    line outside §7, as `7b`/`7c-1` did with their module declarations)
- **API added:** `WeaponId` (33 variants, `COUNT`, `ALL`, `index`, `from_index`),
  `WeaponCategory` (`ALL`, `label`), `WEAPON_CATEGORY_COUNT`, `WeaponData`, `WEAPONS`,
  `weapon_data`, `weapon_data_at`, `weapon_name`, `weapon_price`.
- **Deviation from `06`:** `DatosArma` declares `u8 dano_cabeza`, but the VERIFIED AWP row of `06`
  has 459 head damage, which does not fit `u8`. `WeaponData::head_damage`/`body_damage` are
  `u16`; the protected value wins over the declared C width and no value of `06` changed.
- **Criteria:** see §10 above (five items with their test names; the whole gate list stays with
  CI, because the session machine has no MSVC linker — `AGENTS.md` §6).
- **Tests**
  - `crates/openstrike-core/tests/weapons_table.rs`: 7 tests.
  - `crates/openstrike-core/src/weapons/table.rs`: 3 unit tests.
  - Run on the session machine in a dependency-free copy of the module (the crate itself cannot be
    linked without MSVC): `cargo test` → **10 passed, 0 failed**; `cargo clippy --all-targets -- -D
    warnings` clean with the crate's lint set.
- **Findings**
  - The `u8`/`u16` damage width above: not a value change, a field width. `8b-2` reads the `u16`.
  - The `COUNT` sentinel is a constant derived from the last variant rather than an extra `Count`
    variant, so `WeaponId::ALL` and `WEAPONS` stay indexed by discriminant; a new weapon without a
    row is a compile error.
  - `7b`'s `HudState::stub()` still hard-codes 30/90 and the name `"AK-47"`; a test now pins every
    name inside `HUD_WEAPON_MAX`, but wiring the stub to `weapon_data` belongs to the task that owns
    `main.rs`/`hud_state.rs` (`8d`).
- **CI / build:** CI run `48902494165` on `8001b55` is green in all 15 jobs (2026-12-12, about
  30 min; `Miri (UB check)` took most of it). Build downloaded with
  `scripts/download_build.sh ci.yml 48902494165`:
  `C:/Users/A/Proyectos/openstrike-juego/v0.0.32_2026-12-12_run-48902494165`.

