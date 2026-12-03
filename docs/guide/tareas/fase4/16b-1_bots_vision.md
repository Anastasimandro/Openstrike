# 16b-1 — Bot vision

## 1. Identification

- ID: `16b-1` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/16b-1_bots_vision.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Give the bots perception of enemies through a view cone, distance and a line-of-sight raycast check, with a brief memory of the last sighting.

## 3. Context and initial state

- `16a` leaves navigation; `8b-1` leaves a reusable raycast. There is no perception.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\raycast.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\nav.rs`

## 5. Dependencies

- `16a` ✅.
- `8b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Horizontal and vertical view cone by difficulty.
- Maximum detection distance.
- Line of sight with a raycast against the map.
- Memory of the last sighting (position and tick).
- Simple sound detection (a nearby shot) as a stimulus.
- `Bot::sees(player)` and `Bot::last_sighting()`.
- No shooting or cover yet.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\vision.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_vision.rs`

## 8. Out of scope

- Shooting (`16b-2`) and cover (`16b-3`).
- Perfect vision or wallhack.
- Learning or long memory.
- Smoke occlusion (document it as a limitation).

## 9. Implementation plan

1. Implement the cone test and distance as pure functions.
2. Add the raycast line of sight with a per-tick raycast budget.
3. Add the memory and sound stimulus.

## 10. Acceptance criteria

- [ ] An enemy inside the cone and with line of sight is detected.
- [ ] A wall blocks the detection.
- [ ] Behind the bot nothing is detected.
- [ ] The last sighting is kept for a few seconds.
- [ ] Vision does not go through geometry.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a raycast-count assertion per tick.

## 12. Risks and findings

- Per-tick vision for 10 bots can be costly: limit raycasts per tick.
- Without smoke/occlusion, bots see through smoke; document it.
- Difficulty must be expressed as parameters, not duplicated code.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

