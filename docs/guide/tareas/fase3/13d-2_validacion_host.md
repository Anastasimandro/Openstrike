# 13d-2 — Host validation

## 1. Identification

- ID: `13d-2` · Phase 3 · Status: ✅ done (repo `0.0.62`, 2026-12-23)
- File: `tareas/fase3/13d-2_validacion_host.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Validate on the host every `PKT_EVENTO` against the real state of the player and the world before applying it, with a reliable correction to the client and a logged reason.

## 3. Context and initial state

- `13d-1` left the event protocol; `13b-2` left the input applied; `8*`, `9*`, `10*` left the real actions. There is no authoritative validation of actions.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\events.rs`

## 5. Dependencies

- `13d-1` ✅.
- `13b-2` ✅.
- `8c` ✅.
- `8d` ✅.
- `10c` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A table of checks per event (fire, reload, switch, grenade, plant, defuse, buy, radio).
- Alive state, phase, ammo, fire rate, ownership and economy.
- Rejection without applying and a reliable correction (an event or the next snapshot).
- Logging of the reason per player and event.
- A rate limit per event type.
- No automatic ban.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\validate.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\validate.rs`

## 8. Out of scope

- Implementing the actions.
- Anti-cheat, encryption or cheat detection.
- Lag compensation; changing rules of `06`.

## 9. Implementation plan

1. Implement each check as a pure function over the game state.
2. Build the correction path and the reason log (bounded, no allocation).
3. Test every accepted and rejected case.

## 10. Acceptance criteria

- [x] Reloading without reserve → rejected and corrected.
- [x] Buying without money or outside the zone → rejected.
- [x] Firing without a weapon/ammo or in freeze → rejected.
- [x] Planting outside the zone or without the C4 → rejected.
- [x] Defusing as non-CT or far away → rejected.
- [x] No rejection applies partial effects.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; one test per row of the checks table.

## 12. Risks and findings

- Rejecting a shot must not block the following events.
- The correction cannot reveal hidden information (for example unseen enemy positions).
- The validation uses the tick's state, not the client's.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/03_INPUT_Y_EVENTOS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

```text
RESULT  13d-2 — done
COMMITS  1a2ce48
CI       51218488720 green (all 46 jobs, including fmt, clippy, Tests Linux/Windows,
         no_alloc, Miri with validate, fuzz-smoke, Windows 7 Build and Wine smoke)
FILES    crates/openstrike-core/src/net/validate.rs (new)
         crates/openstrike-core/tests/validate.rs (new)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         .github/workflows/ci.yml (Miri matrix entry, bookkeeping outside §7)
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), VERSION (guide), CHANGELOG.md (guide),
         02_TAREAS.md, 03_CODIGO_MAP.md, multiplayer/03_INPUT_Y_EVENTOS.md,
         tareas/fase3/13d-2_validacion_host.md
TESTS    cargo clippy -p openstrike-core --all-targets --locked -- -D warnings (local:
         green on x86_64-pc-windows-gnu nightly-2026-10-14)
         rustfmt --check on net/validate.rs and tests/validate.rs (green)
         cargo test -p openstrike-core --locked (local: all core tests green,
         including 17 validate tests and 7 no_alloc tests)
CRITERIA
[x] 1. Reloading without reserve → rejected and corrected
    evidence: test reload_checks_weapon_magazine_reserve_and_switch_state
    (drained AK-47 returns NoReserve) and
    test rejected_events_are_corrected_logged_and_never_partially_applied
    (Rejected { NoReserve, Correction::NextSnapshot { host_tick: 200 } })
[x] 2. Buying without money or outside the zone → rejected
    evidence: test buy_checks_phase_zone_money_and_free_slot (broke balance →
    InsufficientFunds; outside the team zone → OutsideBuyZone; wrong phase and
    match over → OutsideBuyPhase; occupied slot → SlotOccupied) and
    test rejected_events_are_corrected_logged_and_never_partially_applied
[x] 3. Firing without a weapon/ammo or in freeze → rejected
    evidence: test fire_checks_active_weapon_ammo_rate_alive_and_phase
    (NoActiveWeapon, NoAmmo on an empty Glock, PhaseClosed in Freeze/Post,
    InvalidFireMode, Dead, NotReady) and test rejecting_a_shot_does_not_block_following_events
[x] 4. Planting outside the zone or without the C4 → rejected
    evidence: test plant_checks_team_c4_site_and_active_phase (OutsideBombSite,
    NoC4, NotTerrorist, Dead, PhaseClosed outside Active, BombNotCarried)
[x] 5. Defusing as non-CT or far away → rejected
    evidence: test defuse_checks_team_range_and_kit_time (NotCounterTerrorist,
    TooFarFromBomb beyond DEFUSE_RANGE 80.0 and on NaN, Dead, BombNotPlanted,
    InvalidDefuseFlag; 320 ticks with kit / 640 without)
[x] 6. No rejection applies partial effects
    evidence: test rejected_events_are_corrected_logged_and_never_partially_applied
    (PlayerView and Bomb state unchanged on rejected Reload, Buy and Plant;
    Validator only updates counters/log and accepted-action timers) and
    test correction_carries_only_the_host_tick_and_no_hidden_information
[x] 7. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 51218488720 green in all 46 jobs
    (Format, Lint, Tests Linux/Windows, Windows 7 Build and Wine smoke, Miri with
    validate); no unsafe in core (forbid); no_alloc test green (7 passed);
    validation_allocates_nothing (50 cycles, 0 allocations)
FINDINGS 1. `pub mod validate;` + re-exports in core/src/net/mod.rs and the
         `validate` entry in the Miri matrix of ci.yml are bookkeeping outside §7
         (same pattern as 13d-1 and earlier tasks).
         2. TUNING values with no source in `06`: EVENT_RATE_MAX [32, 4, 8, 8, 4, 8,
         16, 1], EVENT_RATE_WINDOW [64 × 7, 128], DEFUSE_RANGE 80.0, GRENADE_THROW_TICKS
         26, GRENADE_PER_ROUND_LIMIT 4, BUY_MAX_QUANTITY 4 and FIRE_MODE_MAX 1; the
         Buy item ids (0–32 WeaponId index, 33–41 Equipment::ALL index), Radio range
         0–7 and all checks are recorded in multiplayer/03 §8.1.
         3. Each event of a valid type is charged to its rate window before the
         payload checks, so rejected events count against the limit, but a rejected
         event never updates accepted timers and never bans; a rejected shot does not
         block following events below the event-type cap.
         4. Defuse flag 0 (release) passes the same checks as flag 1; a dead player may
         buy because the §8 Buy row lists only phase, zone, money and free slot; the
         knife (zero magazine) can swing; the C4 is refused as NoAmmo; rows without a
         phase in §8 (Reload, Switch, Grenade, Defuse) are not phase-gated beyond
         their listed state checks (Plant needs Active, Fire needs Buy or Active).
         5. The check API and Validator are pure core pieces; applying accepted events
         and wiring Validator/EventWindows into the host loop (main.rs) stay outside
         §7 and belong to 13e.
NOT VERIFIED The 2-player manual test and host-loop wiring (belong to 13e); local
          Miri was not run (CI Miri jobs cover the validate binary and the lib).
VERSIONS: guide 3.10.32 · repo 0.0.62+1a2ce48 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.62_2026-12-23_run-51218488720
NEXT     13e (LAN vertical slice, needs 13c-3 ✅, 13d-2 ✅ and 14a ⬜); 14a is
         startable in board order (remote state, needs 13b-3 ✅ and 8e ✅) — do not
         start it
```

