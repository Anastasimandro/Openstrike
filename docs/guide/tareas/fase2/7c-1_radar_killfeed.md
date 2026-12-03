# 7c-1 — Radar and kill feed

## 1. Identification

- ID: `7c-1` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/7c-1_radar_killfeed.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add a team radar and a kill feed with fixed memory, integrated in the HUD, without revealing enemies that should not be visible and without per-frame allocations.

## 3. Context and initial state

- `7b` left the basic HUD; `M-4` left zones and map bounds. There is no kill feed or radar.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`

## 5. Dependencies

- `7b` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- 2D radar using the map bounds and the team's positions.
- Only teammates are shown; visible enemies are decided by the host and arrive as state, never by client-side cheats.
- Circular kill feed of 5 entries, 5 s timeout with fade.
- API `KillFeed::add(killer, victim, weapon)`.
- Fixed arrays, no per-frame allocation; integrated in `Hud::draw`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\hud.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\radar.rs` (new)

## 8. Out of scope

- Spectator (`15`), statistics (`18`).
- Anti-cheat or advanced visibility tracing.
- Textured minimap or interactive zoom.

## 9. Implementation plan

1. Read the map bounds API; compute the radar transform.
2. Implement the fixed ring for the kill feed with timeouts.
3. Draw the radar and the feed.

## 10. Acceptance criteria

- [ ] The radar shows the map and teammates in the right position (transform tests).
- [ ] It does not show unconfirmed enemies.
- [ ] The kill feed shows at most 5 entries and they disappear after 5 s (ring tests).
- [ ] No per-frame allocations; it does not cover the rest of the HUD.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Pure tests of the radar transform and of the ring/timeouts; `gl-smoke` pixel check.

## 12. Risks and findings

- The bounds must include the whole map, not only the test room.
- The radar must not become a wallhack; enemy information is authoritative on the host.
- Long names must be truncated (`FixedStr`).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

