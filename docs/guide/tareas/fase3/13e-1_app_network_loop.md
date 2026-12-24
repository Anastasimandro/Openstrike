# 13e-1 — App network loop wiring (host and client)

## 1. Identification

- ID: `13e-1` · Phase 3 · Status: ✅ done (2026-12-24)
- File: `tareas/fase3/13e-1_app_network_loop.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.
- Created 2026-12-23 from finding `F-13e-1` of blocked task `13e` (`tareas/fase3/13e_vertical_lan.md` §14a).

## 2. Objective

Wire the host and client network sessions into the app match loop: after the `12c` multiplayer menu handshake, both sides enter `AppState::Game` and exchange 30 Hz inputs (`PKT_INPUT`), 20 Hz snapshots (`PKT_SNAPSHOT`) and reliable events (`PKT_EVENTO`) over ENet; the client predicts and reconciles its own player, the host validates every event with `Validator` and simulates every slot, remote players are tracked in `RemotePlayer` and drawn as a simple placeholder, and the HUD and a switchable network/correction log reflect the match. A headless loopback test in `openstrike-net` proves the two-session slice end to end. Real 2-PC LAN evidence remains task `13e`.

## 3. Context and initial state

- `12c` (`crates/openstrike/src/ui/multiplayer_screen.rs`, `main.rs`) only opens the host/client `HostSession`/`ClientSession` handshake from the menu. `MultiplayerScreen::service()` is called only in `AppState::Menu`; its sessions are private and there is no hand-off to the game.
- `crates/openstrike/src/main.rs` `AppState::Game` runs a single local `Simulation` (`PhysPlayer` + `Map` + `Broadphase` + inventory/HUD). The app loop has no network session, no input send, no snapshot receive/apply, no prediction/reconciliation, no event validation, no remote player state and no `net-stats`/correction log. `ClientSession`/`HostSession` expose no raw send API to the app (`03_CODIGO_MAP.md` finding on `13c-1`).
- The headless pieces exist and are tested: `openstrike_core::net::{client_input, input_queue, predict, reconcile, snapshot, events, validate, remote, session, protocol}` and `openstrike_net::{handshake, session_glue, transport, stats}`. `SessionGlue` mirrors joins/leaves between `HostSession` and `Session`.
- `main.rs` only wires weapon switching and inventory HUD (`8d`); firing, reloading, health and rounds are core modules without app wiring yet. The V-01 slice of `13e` requires movement, jump, shooting, reloading, weapon switching and a coherent HUD, so this task also wires the minimal existing fire/reload/switch paths needed by that slice, using the existing core APIs and event path without inventing gameplay values.
- Task `13e` is blocked (board ⛔): finding `F-13e-1` is this missing wiring and finding `F-13e-2` is the missing real 2-PC LAN/Windows 7 environment.
- Reference repository state: `main` at `4d5d2b6` (repo `0.0.63`, guide `3.10.34`). No local Rust toolchain: CI is the build authority.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\11_GUIA_EJECUTOR.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\12_TRAMPAS_CONOCIDAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md` (read only; never edited)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\06_PRUEBAS_Y_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\multiplayer_screen.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\state.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\lib.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\handshake.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\session_glue.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\stats.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\mod.rs` and its submodules (`client_input`, `input_queue`, `predict`, `reconcile`, `snapshot`, `events`, `validate`, `remote`, `session`, `protocol`)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\inventory.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\reload.rs`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\fase3\13e_vertical_lan.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\fase2\12c_menu_multiplayer.md`

## 5. Dependencies

- `12c` ✅.
- `13b-1` ✅.
- `13b-2` ✅.
- `13b-3` ✅.
- `13c-1` ✅.
- `13c-2` ✅.
- `13c-3` ✅.
- `13d-1` ✅.
- `13d-2` ✅.
- `14a` ✅.
- `8c` ✅.
- `8d` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

Closed list of what this task implements:

1. **New `openstrike-net` match-loop module** (`match_loop.rs`): a host runtime and a client runtime that own the handshake session, the core net states and fixed-size arrays for at most `MAX_PLAYERS` (10) slots, with no heap allocation in the per-tick/per-frame update (the only accepted send allocations are the documented `rusty_enet` ones, D-22); the session token is never logged.
2. **Host path**:
   - Non-blocking `service` of the host handshake and `SessionGlue` once per frame; mirror joins/leaves and drain `SessionEvent` for reliable announcements; remove a leaving player's input queue, snapshot history entry and player slot.
   - Receive `PKT_INPUT` on channel 1, feed `InputQueues::receive_packet`/`receive_cmd` and `apply_tick(slot, host_tick)`; apply the resulting `AppliedInput` per slot at 64 Hz using existing `PhysPlayer`/`Broadphase` physics (`phys_input_from_cmd` and the jump-held rule of `13b-2`); track `last_input_tick` per slot.
   - Build and send `PKT_SNAPSHOT` on channel 1 at 20 Hz with `SnapshotScheduler`/`build_snapshot`/`SnapshotHistory`, carrying every active slot; use the unchanged 31 B player state and snapshot format.
   - Receive `PKT_EVENTO` on channel 0, decode and validate each event with `Validator` (`13d-2`): accept and broadcast reliably to all peers, reject without applying and follow the `Correction::NextSnapshot`/reason-log path; apply accepted fire/reload/switch effects through the existing core action APIs. Keep the bounded reason log, `ValidationCounters`, `EventCounters` and `EventWindows`.
   - Handle disconnect/timeout/host-closed and leave events cleanly (no crash, slot released).
3. **Client path**:
   - Sample local input at 64 Hz ticks, use `ClientInput`/`InputClock` to send `PKT_INPUT` at 30 Hz on channel 1 (add/expose the minimal `ClientSession` send path needed; no protocol change); keep the prediction ring.
   - Predict the local `PhysPlayer` with `Prediction` over the loaded map; receive `PKT_SNAPSHOT` on channel 1, decode and reconcile through `Reconciler::reconcile`; expose `ReconcileCounters` (corrections, snaps, mean/max error).
   - Feed every remote slot's snapshot into `RemotePlayer::record`/`advance_time` (latest pose only; no interpolation until `14b-1`); mark unstable/frozen as `14a` defines.
   - Send local fire/reload/switch actions as reliable `PKT_EVENTO` on channel 0 using `EventSeq`/`EventWindows`; receive and apply accepted host events locally; expose `EventCounters`.
   - Surface `NetStats` counters/rates/discards (`net-stats` feature) and an RTT value only if the transport already exposes one; do not invent RTT or loss figures.
4. **App wiring** (`main.rs`, `ui/multiplayer_screen.rs`, `ui/state.rs`):
   - Hand-off from the multiplayer screen to the match: host enters `AppState::Game` once its handshake has an accepted client (the first mirrored join), client enters `AppState::Game` when `ClientState::Accepted`/`Connected`; both load the match map and reset local simulation/inventory/HUD and network clock.
   - Leaving the match with Backspace or disconnect closes/disconnects the session cleanly, releases the socket and returns to `Menu` with a clear status message; the host keeps running if a client leaves; the token never appears in logs or messages.
   - Host frame loop: service networking once per frame outside the tick; tick each active slot at 64 Hz; snapshot sends at 20 Hz; event processing; local camera and HUD from the host's own slot.
   - Client frame loop: local prediction/reconciliation at 64 Hz, input sends at 30 Hz, snapshot handling, remote state update, local HUD from predicted/reconciled state and inventory.
   - Local action wiring for the V-01 slice: fire, reload and weapon switching through the existing core APIs and the reliable event path; HUD ammo/weapon/health coherent on both sides; no new gameplay values or rules.
   - Switchable once-per-second summary log (frame loop, never inside the tick; D-40) of network counters, corrections/snaps, validator accepts/rejects and remote unstable state; logging off by default, no file writes from the tick.
5. **Remote placeholder rendering**: draw each active remote player as a simple world-space placeholder (new `renderer/remote.rs`, fixed batch, no heap allocation in `draw_frame`, within the 150 draw-call budget and the 512×512 texture limit) at its latest `RemotePlayer` pose; no MD2 models and no interpolation in this task.
6. **Tests**: a deterministic headless `openstrike-net/tests/vertical_slice.rs` loopback test plus app unit tests for menu↔match transitions and remote placeholder drawing/no-alloc smoke as applicable (see §11).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\match_loop.rs` (new)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\lib.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\handshake.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\session_glue.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\vertical_slice.rs` (new)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\multiplayer_screen.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\state.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\remote.rs` (new)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\gl_smoke.rs`
- Documentation files listed in §13 (including the task card and `02_TAREAS.md` / `03_CODIGO_MAP.md`).

No other file may be created or modified without express authorisation. In particular `crates/openstrike-core/**` is **not** allowed: if a core API gap blocks the scope, stop and document the finding instead of editing core. No dependency may be added (`Cargo.toml`/`Cargo.lock` untouched); `fix` the wiring with the crates already listed in `05_REFERENCIA_LIBS.md`. If a CI job needs an entry change, record it as a finding/ask first.

## 8. Out of scope

- Real 2-PC LAN validation, video/log evidence, RTT/loss measurements for `V-01` (`13e`); Windows 7 manual verification (`W7-1`).
- Reconnection (`13g`), spectator (`15`), host migration, matchmaking, NAT traversal.
- Remote interpolation (`14b-1`), MD2 models (`14b-2`), lag compensation, remote animation or weapon viewmodels.
- Changing the 31 B snapshot, `PKT_INPUT`/`PKT_SNAPSHOT`/`PKT_EVENTO` wire formats, protocol constants, tick/input/snapshot rates, or any value of `06`.
- Full gameplay systems beyond the V-01 slice: grenades, C4 plant/defuse, economy/buying, radio, round transitions/scoreboard, bots; if wiring fire/reload/switch exposes a missing gameplay rule, record it and leave it for its own task.
- HUD/radar/kill-feed redesign, menu redesign, settings changes, new assets or textures, audio work, optimisation (`20`).
- Changing or adding tests outside the scope to hide failures.

## 9. Implementation plan

1. Read the mandatory references, the existing `net`/`core::net` APIs and their tests, and `main.rs`/`multiplayer_screen.rs`/`renderer/mod.rs`.
2. Expose the minimal send/poll surface needed from `ClientSession`/`HostSession` (without changing handshake behaviour, token handling or wire formats), keeping the existing loopback/handshake tests green.
3. Implement `match_loop.rs` host/client runtimes with fixed arrays over the existing core APIs; keep the per-tick/per-frame paths allocation-free (outside documented `rusty_enet` send internals).
4. Add `net/tests/vertical_slice.rs` loopback coverage early and make it deterministic on Linux and Windows.
5. Wire `MultiplayerScreen` hand-off and `main.rs` menu↔match transitions, host/client loop, action events (fire/reload/switch) and HUD; keep offline `Play` unchanged.
6. Add `renderer/remote.rs` placeholder drawing; verify draw calls, no steady-frame allocations and the 512×512 texture limit (extend `gl_smoke.rs` if useful).
7. Add the switchable once-per-second network/correction summary log outside the tick; never log the token.
8. Run the format/lint/test gates and CI; perform a single-PC two-instance loopback smoke (127.0.0.1) and record it as functional evidence only (not a LAN measurement). Do not claim `V-01`.
9. Update documentation/version/build bookkeeping and write the Result, then **stop**.

## 10. Acceptance criteria

- [ ] Host (Create match) and client (Join match) leave `MultiplayerScreen` and both enter `AppState::Game` with the same map; Backspace/ESC returns to `Menu` and closes/disconnects the session cleanly; no token appears in any log or UI message.
- [ ] Client sends `PKT_INPUT` at 30 Hz on channel 1 and the host applies it at 64 Hz through `InputQueues`/`apply_tick`; the host sends `PKT_SNAPSHOT` at 20 Hz on channel 1 and the client decodes and reconciles it through `Reconciler`.
- [ ] The client predicts its local `PhysPlayer` with `Prediction`; movement and jump match the host authoritative result within the `Reconciler` threshold in the loopback test, and the local player cannot cross walls (existing collision/physics unchanged).
- [ ] Reliable `PKT_EVENTO` events travel on channel 0; the host validates each with `Validator`, applies accepted effects via existing core APIs, broadcasts accepted events and rejects invalid ones without partial effects; the reason log and counters are bounded and exposed.
- [ ] Remote slots are recorded in `RemotePlayer` (latest pose, no interpolation) and drawn as a fixed placeholder within the draw-call budget; local HUD weapon, ammo and health reflect the predicted/reconciled or authoritative state.
- [ ] Fire, reload and weapon switch are wired through the existing core APIs and the event path for the V-01 slice; HUD values are coherent on both peers in the loopback run.
- [ ] A switchable once-per-second summary (network counters/rates/discards, corrections/snaps, accepts/rejects) is logged from the frame loop only (never from the tick; D-40); no token is logged.
- [ ] `net/tests/vertical_slice.rs` proves connect → match → movement/jump → 30 Hz input → 20 Hz snapshots → prediction/reconciliation → remote state → accepted and rejected event → leave/disconnect over `127.0.0.1`, green on Linux and Windows CI.
- [ ] Deterministic update steps (input decode/apply, prediction/reconciliation, snapshot build, remote record, validation) allocate **0** heap memory under the counting allocator; steady render frames allocate **0** (gl-smoke) and stay within the draw-call budget; only documented `rusty_enet` accepted-send allocations are allowed.
- [ ] A single-PC two-instance loopback smoke (two app instances on 127.0.0.1) is recorded in the Result with build path and observed logs; it is not presented as `V-01` nor as RTT/loss measurement.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes; no value of `06`, invariant, tick rate or frequency moved; no new dependency.

## 11. Tests

- `cargo test -p openstrike-net --locked` (CI job `net-loopback`, Linux and Windows): new `tests/vertical_slice.rs` plus existing loopback/handshake/packet tests.
- `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --check` (CI jobs `test-linux`, `test-windows`, `clippy`, `fmt`).
- Existing CI gates: `no-alloc`, `gl-smoke` (updated for the remote placeholder if added), `miri`, `win7-build`, `wine-smoke`, `version-check`.
- Manual pre-validation on one PC: download the same build twice (two folders) or launch two instances, host Create match on 127.0.0.1 (manual IP and token), client Join, play ~2 minutes: run, jump, shoot, reload, switch weapon, check HUD on both windows and no wall crossing, leave and verify clean return; attach logs and note the result in the Result. Real LAN V-01 stays with `13e`.

## 12. Risks and findings

- `ClientSession`/`HostSession` keep their sessions private; adding a minimal send/receive API must not break handshake state, token redaction or `13c-1` contracts.
- `rusty_enet` allocates on accepted sends (documented crate exception D-22); all new deterministic logic must stay allocation-free and the renderer must keep zero allocations in steady frames.
- `main.rs` is currently single-player; introducing fixed per-slot simulation must not change offline `Play`, physics determinism or the 64 Hz accumulator.
- Fire/reload/switch may lack app/event glue beyond the core APIs; wire only what exists, do not invent rules or values, and record any missing core API as a finding instead of touching `core/**`.
- The loopback smoke proves functional wiring only: its RTT/loss are not valid `H-03`/`H-04` measurements and must not be written as measured figures in `08_HIPOTESIS_PRUEBAS.md`.
- `13e` still needs a second PC and a Windows 7 client/VM; this task does not remove `F-13e-2`.
- Scope is large for one session: if an out-of-scope issue or missing dependency appears, stop, document it and open a finding rather than expanding §7/§6 on your own.

## 13. Documentation to update

- `02_TAREAS.md`: status and result; update `13e` dependency once this task is done.
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants for the new module and app wiring.
- Repository `VERSION`, `CHANGELOG.md`, `GUIDE_VERSION` and `C:\Users\A\Proyectos\Openstrike\docs\guide\*` copies (bookkeeping of `10_VERSIONES.md` §4); and the guide `VERSION` and `CHANGELOG.md` for the documentation session.
- `multiplayer/02_TRANSPORTE_ENET.md`, `multiplayer/03_INPUT_Y_EVENTOS.md`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`: implementation notes only where the wiring adds public APIs or behaviour.
- `08_HIPOTESIS_PRUEBAS.md`: only if a real measurement is taken (loopback smoke is not one).
- This task file: Result section (see §14).

## 14. Session report

Use the template of `01_FLUJO_AGENTE.md` §7: task, status, what was done, files, tests, CI, build, **versions**, findings and next. Add the "Result" section at the end of this file with commit, CI run, files, tests, findings and `BUILD: <path>` when applicable.

## 15. Definition of done

The task is finished when:

1. The scope is implemented inside §7.
2. Every acceptance criterion of §10 is verified one by one.
3. The tests of §11 were run and their result recorded.
4. The status documentation and versions are updated.
5. The report is written in the Result section.
6. The agent **stops** and does not start another task.

## 16. Result

```text
RESULT  13e-1 — done
COMMITS  fba4515 (implementation + docs + version 0.0.64), 641bc04 (transport
         transient peer-reset tolerance), 1c510c5 (fix duplicate #[test]
         attribute); final head 1c510c560508c5eeabe911e113606c872c5b9b37
CI       51611958732 green (all jobs: fmt, clippy, Tests Linux/Windows,
         net-loopback Linux/Windows, net-interop, gl-smoke, no_alloc, ASan,
         Miri matrix including no_alloc, fuzz-smoke, wine-smoke, win7-build with
         import gate, version-check); earlier red run 51609509127 was cancelled
         after the duplicate #[test] attribute failed compile (fixed by 1c510c5)
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.64_2026-12-24_run-51611958732
FILES    crates/openstrike-net/src/match_loop.rs (new)
         crates/openstrike-net/src/{lib,handshake,session_glue}.rs
         crates/openstrike-net/tests/vertical_slice.rs (new)
         crates/openstrike-net/src/transport.rs (transient peer-reset tolerance)
         crates/openstrike/src/{main.rs,ui/multiplayer_screen.rs,renderer/mod.rs}
         crates/openstrike/src/renderer/remote.rs (new)
         crates/openstrike/tests/gl_smoke.rs
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), guide VERSION/CHANGELOG.md, 02_TAREAS.md,
         03_CODIGO_MAP.md, multiplayer/02–04, this card
TESTS    local: cargo test -p openstrike-net --test vertical_slice --locked (2 passed:
         loopback_vertical_slice, deterministic_update_steps_allocate_nothing);
         cargo test -p openstrike-net --lib --locked (13 passed);
         cargo test -p openstrike-net --test handshake_loopback --locked (9 passed);
         local clippy on openstrike-net and openstrike (our files clean; stable 1.100
         clippy adds pre-existing platform/sysinfo lints not present on the pinned
         nightly); app tests and gl_smoke run in CI (local GNU toolchain lacks SDL2 DLLs
         and the Linux GL context)
CRITERIA
[x] 1. Host/client enter Game on the same map; Backspace/ESC and disconnect return to
        Menu cleanly; no token in logs/messages
    evidence: multiplayer_screen::take_handoff + hand-off unit test, main.rs
        start_network_match + leave_match/service checks, logs checked in vertical_slice
[x] 2. 30 Hz PKT_INPUT channel 1 applied at 64 Hz through InputQueues/apply_tick; 20 Hz
        PKT_SNAPSHOT channel 1 decoded/reconciled through Reconciler
    evidence: HostMatch::tick/ClientMatch::tick, vertical_slice asserts input count,
        snapshot count and reconcile counters
[x] 3. Client predicts via Prediction; movement/jump match authority within threshold;
        no wall crossing
    evidence: vertical_slice movement+jump, east-wall run and final error < 1.0 u
[x] 4. Reliable PKT_EVENTO channel 0 validated with Validator; accepted broadcast/applied;
        rejected without partial effects; bounded reason log/counters exposed
    evidence: HostMatch::validate_and_apply_event/broadcast_event, vertical_slice accepted
        fire/reload/switch and rejected switch (slot 9, reason log, no state change)
[x] 5. Remote slots in RemotePlayer latest pose, fixed placeholder within budget; local
        HUD weapon/ammo/health coherent
    evidence: vertical_slice remote host snapshot + host/client HUD compare; remote.rs
        unit tests; gl_smoke placeholder check (≤1 draw call, no GL object, 0 alloc)
[x] 6. Fire/reload/switch wired through existing core APIs/event path; HUD coherent both
        peers
    evidence: match_loop event effects, main.rs action wiring, vertical_slice fire →
        reload → switch and HUD equality
[x] 7. Switchable once-per-second summary from frame loop only, off by default, no token
    evidence: F2 toggle in main.rs, log_network_summary after ticks (never inside tick),
        token-free fields
[x] 8. net/tests/vertical_slice.rs loopback proves connect → match → movement/jump →
        30 Hz input → 20 Hz snapshots → prediction/reconciliation → remote state →
        accepted/rejected event → leave/disconnect on 127.0.0.1
    evidence: test loopback_vertical_slice passes locally; Linux/Windows CI
[x] 9. Deterministic update steps allocate 0 under counting allocator; steady render
        frames 0 (gl-smoke) and within budget; only documented rusty_enet send allocs
    evidence: deterministic_update_steps_allocate_nothing, gl_smoke remote block, existing
        no_alloc/gl-smoke jobs
[x] 10. Single-PC two-instance loopback smoke recorded (functional only, not V-01/RTT/loss)
    evidence: two instances of build v0.0.64_2026-12-24_run-51611958732 on 127.0.0.1,
        host Create match (port 27015) + client Join with the copied token; both logs:
        "state menu -> game: map 'sala_prueba' ... (multiplayer host/client)"; host F2
        summary showed players=2 and rates (~1540 B/s sent, ~540 B/s received, drop=0/0),
        then client Backspace: client log "match: client session closed (slot Some(1))" /
        "state game -> menu", host stayed in Game with "net host ... players=1 ... drop=0/0"
        (no "host network error"), then host Backspace: "match: host session closed" /
        "state game -> menu"; both "OpenStrike closed cleanly". Logs kept at
        C:\Users\A\AppData\Local\Temp\opencode\smoke\evidence_v0.0.64_run-51611958732\
        {host,client}.log. Functional evidence only, not V-01 and not RTT/loss;
        08_HIPOTESIS_PRUEBAS.md untouched.
[x] 11. Rust gates: fmt, clippy -D warnings, tests Linux/Windows, Windows 7 build/import
        gate, no_alloc, no unsafe in core, no 06/invariant/rate change, no new dependency
    evidence: CI run 51611958732 green in every job (see CI line)
FINDINGS
- The two-instance smoke exposed a real disconnect bug: on Windows a client closing its
  UDP socket without waiting for the ENet disconnect produced WSAECONNRESET (10054) in
  HostSession::poll_match and the app returned the host to Menu. Fixed in 641bc04:
  Transport::poll/service ignore transient peer-reset socket errors (ConnectionReset,
  ConnectionRefused, ConnectionAborted, TimedOut, Interrupted, WouldBlock); other
  socket failures still return TransportError::Service. Unit test
  transient_peer_reset_errors_do_not_abort_the_loop; the smoke re-run on the final build
  confirmed host stays in Game and players drops 2->1 after the client leaves.
- Core API gaps: none blocking. The client spawn is chosen as the first T spawn of the
  map (first remote joins T against the CT host); snapshots correct any mismatch via
  reconciliation.
- Host validation uses RoundPhase::Active/round 1/Bomb::new as the V-01 placeholder until
  10a/10c wiring; HUD phase/round fields remain at the HudState::stub() defaults.
- settings has no rebindable Fire/Reload actions yet; network matches use left mouse and
  R (offline Play unchanged). Accepted non-V-01 events are broadcast without local effect.
- PKT_EVENTO has no origin slot; the client matches its own accepted events with a fixed
  64-entry sent-event echo ring; other broadcasts are counted as remote.
- Local header/link path restrictions: Cargo.toml/Cargo.lock only changed for the mandatory
  workspace version bump (no dependency added); docs/guide copies updated with the guide.
- Stable 1.100 clippy on this machine reports pre-existing sysinfo lints; the pinned
  nightly CI run is the authority.
- Red CI run 51609509127 failed compile because the new transport unit test carried a
  duplicated #[test] attribute (insertion kept the one above the existing test); fixed
  by 1c510c5, no test or assertion was removed (the existing discards test got its
  attribute back).
NEXT: stop; 13e remains blocked on F-13e-2 (real 2-PC LAN / Windows 7 client)
```
