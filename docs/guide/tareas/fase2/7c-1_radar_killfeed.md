# 7c-1 — Radar and kill feed

## 1. Identification

- ID: `7c-1` · Phase 2 · Status: ✅ done (repo `0.0.31`, 2026-12-11)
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

## 16. Result

**Files**

- `crates/openstrike-core/src/hud_state.rs`: `Radar` (`set_bounds`, `bounds`, `push_teammate`,
  `push_enemy(x, z, visible)`, `clear_points`, `points`), `RadarPoint`, `RadarKind`,
  `RADAR_MAX_POINTS` 10; `KillFeed` (`add`, `tick`, `entry`, `len`, `clear`), `KillEntry`
  (`killer`, `victim`, `weapon`, `ticks_left`, `is_active`, `alpha`, `line`),
  `KILL_FEED_CAPACITY` 5, `KILL_NAME_MAX` 24, `KILL_LINE_MAX` 80, `KILL_FEED_TICKS` 320,
  `KILL_FEED_FADE_TICKS` 64. `HudState` gains `radar` and `kill_feed`; `tick` advances the feed.
- `crates/openstrike/src/renderer/radar.rs` (new): `RadarLayout`, `KillFeedLayout`, `row_y`,
  `fade`, `project`, `draw_radar` and the constants above their tables.
- `crates/openstrike/src/renderer/hud.rs`: the radar joins the shape batch and the feed lines
  are measured before the batch and drawn right-aligned after the text layer.
- `crates/openstrike/src/renderer/mod.rs`: one line, `pub mod radar;` — **outside §7**, the same
  deviation `7b` recorded for its module declarations.
- Tests: `crates/openstrike/tests/gl_smoke.rs` (radar/feed block) and
  `crates/openstrike-core/tests/no_alloc.rs` (radar/feed scenario) — the files the card's §11
  names as the place of those two checks.

**Tests** — local, pinned nightly `2026-10-14` on the gnu host:

- `cargo clippy -p openstrike-core --all-targets -- -D warnings`: exit 0.
- `cargo clippy -p openstrike --all-targets -- -D warnings`: exit 0.
- `cargo test -p openstrike-core`: green (all suites, including the 14 `hull` and the 7
  `no_alloc` tests, one of them the new radar/feed scenario).
- `rustfmt --check` on the five touched files: exit 0.
- **Not run locally:** the `radar.rs` and `hud.rs` unit tests and `gl_smoke` need the SDL2
  libraries of the app crate, which this machine does not have (`cannot find -lSDL2_mixer`).
  They are compiled by the clippy pass; their run is the CI job.

**Criteria**

| # | Criterion | Evidence |
|---|---|---|
| 1 | Radar shows the map and teammates in the right position | `radar.rs`: `the_map_centre_lands_in_the_centre_of_the_radar` (centre and four corners), `a_wide_map_keeps_its_shape_in_the_radar` (one scale for both axes), `the_radar_sits_in_the_top_left_corner_without_covering_the_hud`; `gl_smoke` draws the panel and the teammate blip |
| 2 | It does not show unconfirmed enemies | `hud_state.rs`: `the_radar_never_shows_an_unconfirmed_enemy` (`push_enemy(.., false)` is refused); `gl_smoke` compares the frame with and without a confirmed enemy |
| 3 | At most 5 entries, gone after 5 s | `hud_state.rs`: `the_kill_feed_keeps_five_entries_and_drops_the_oldest`, `a_kill_entry_fades_and_disappears_after_five_seconds` (320 ticks, linear 64-tick fade) |
| 4 | No per-frame allocation; it does not cover the rest of the HUD | `no_alloc`: `the_radar_and_kill_feed_do_not_allocate` (1 000 ticks, 0 allocations); `gl_smoke` 60 steady frames at 0 allocations; layout test keeps the radar left of the centre and above the panels |
| 5 | Common gates: fmt, clippy, tests on Linux and Windows, Windows 7 build, no `unsafe` in core, `no_alloc` | fmt and clippy exit 0 locally; core tests green locally; `hud_state.rs` has no `unsafe`; `no_alloc` green; the CI jobs (`test-linux`, `test-windows`, `win7-build`, `gl-smoke`, `miri`) are the remaining evidence — see the CI line |

**CI** — run `48896250688` on `493ed9f`, all 15 jobs green (`fmt`, `clippy`, Tests Linux and
Windows, `miri`, `asan`, `no-alloc`, `deny`, `fuzz-smoke`, `gl-smoke`, `version-check`,
`win7-build`, `wine-smoke`, `Legacy C Build` and the lockfile job).
**BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.31_2026-12-12_run-48896250688`.

**Findings**

- `7c-2` (next row) needs `10a`, so it cannot start; the first startable unit after this one is
  `8a` (weapon table).
- The kill feed has no producer yet: `9b`/`8e`/`13d` call `KillFeed::add` when they exist, and
  `main.rs` is outside §7, so the in-game feed stays empty this session. The radar likewise gets
  its bounds and blips from `main.rs`/`13b-1` later; the module is unit-tested here.
- The HUD keeps its 5 s countdown in `HudState::tick` because `main.rs` is outside §7; a later
  task that takes the feed over must not tick it twice.

