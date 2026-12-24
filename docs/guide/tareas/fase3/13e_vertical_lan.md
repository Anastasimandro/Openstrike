# 13e — LAN vertical slice, 2 players

## 1. Identification

- ID: `13e` · Phase 3 · Status: ⛔ blocked (2026-12-23; see §14a)
- File: `tareas/fase3/13e_vertical_lan.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Validate end to end a 2-player match on a real LAN: connection, movement, input, snapshots, prediction, reconciliation, shooting and basic rounds, with recorded evidence.

## 3. Context and initial state

- `13c-3`, `13d-2` and `14a` leave the network functional; `7b`/`7c-*` leave the HUD; `8*`/`10a` leave weapons and rounds. There is no real 2-player test.
- The host may run Windows 10 and the client a Windows 7 machine (the Windows 7 LAN step of `W7-1` is done here).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\06_PRUEBAS_Y_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`

## 5. Dependencies

- `13c-3` ✅.
- `13d-2` ✅.
- `14a` ✅.
- `13e-1` (app network loop wiring; created 2026-12-23 from F-13e-1) ⬜ pending.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Host on one PC, client on another, manual IP and token.
- Play 2 minutes: run, jump, shoot, reload, switch weapon.
- Check the HUD is coherent on both.
- Check that the client does not go through walls.
- Record RTT, loss and corrections.
- Document findings and limitations.
- A design failure is **not** fixed here: a task is opened.

## 7. Allowed files

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\fase3\13e_vertical_lan.md` (the Result section) and `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md` (measurements)

## 8. Out of scope

- 10 players (V-07); Radmin (V-08) and Internet (V-09).
- Reconnection (`13g`); optimisation (`20`).
- Changing the protocol design.

## 9. Implementation plan

1. Download the latest green Windows artifact on both PCs (same build).
2. Run the V-01 procedure; capture logs and video.
3. Record the measurements with the template; open tasks for findings.

## 10. Acceptance criteria

- [ ] The 2 players connect in < 5 s.
- [ ] Movement looks smooth on both.
- [ ] Shooting, reloading and switching work and match on the HUD.
- [ ] Walls are not crossed.
- [ ] There are no disconnections in 2 minutes.
- [ ] Logs and video are attached.
- [ ] Findings are recorded with an associated task.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Manual V-01 on a real LAN; the correction log (`net-stats` feature) is attached.

## 12. Risks and findings

- The Windows firewall may block UDP 27015.
- A high RTT without lag compensation shows in the impacts; document it.
- Phases 2–4 start only after the user authorises them (PD-3).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `08_HIPOTESIS_PRUEBAS.md`: V-01 results.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

---

## 14a. Result — 2026-12-23 (blocked, nothing verified)

**Status: blocked (board ⛔).** The session was the first startable unit in board order:
`M-6c` is ⛔ (`PD-5`), `M-10` and `W7-1` need the Windows 7 environment, phases 2 and the
rest of phase 3 are either done or depend on this task/`13e`, and `13e`'s dependencies
`13c-3`, `13d-2`, `14a` and the `M-9` gate are ✅. `13e` is a **manual real-LAN validation**
and two hard blockers prevent it:

1. **No 2-PC LAN environment.** Every step of §9/§11 needs two real machines on the same
   LAN (the card suggests a Windows 10 host and a Windows 7 SP1 x64 client) plus logs and
   video recorded by a human. This session machine is a single Windows 10 PC; no second
   machine, no Windows 7 client and no real LAN are available. No V-01 run was performed,
   so **no criterion of §10 is checkable** and nothing is claimed as verified.
2. **No in-game network wiring in the app.** The card assumes "`13c-3`, `13d-2` and `14a`
   leave the network functional", but those units only add the headless core and
   `openstrike-net` APIs. Code inspection of the current main (`4d5d2b6`):
   - `crates/openstrike/src/main.rs`: `MultiplayerScreen::service()` is called only while
     `AppState::Menu` (`main.rs:580–588`); the `AppState::Game` loop (`main.rs:612–635`)
     ticks the local `Game` only. A grep over `crates/openstrike/src` finds no use of
     `ClientInput`, `Prediction`/`Reconciler`, `SnapshotScheduler`, `Validator`,
     `RemotePlayer`, `HostSession`/`ClientSession` input/snapshot/event send or receive.
     There is no transition from a successful handshake into `AppState::Game`, no remote
     player rendering, no snapshot application and no correction/`net-stats` log in the
     app.
   - `crates/openstrike/src/ui/multiplayer_screen.rs` (`12c`): only the host/client
     handshake UI; its `ClientSession`/`HostSession` are private to the screen, and the
     screen only reports `Connected`/`Hosting` text.
   - `03_CODIGO_MAP.md` already records this gap: "Host/app wiring (`main.rs`,
     `ui/multiplayer_screen.rs`, `openstrike-net` glue stay with `13e`)" and the
     `ClientInput` finding ("Socket send wiring in the app client loop ... stays for a task
     allowed to touch those files"). The missing gameplay loop wiring is app/net code, not
     docs, and **is outside §7**, so it cannot be implemented in this task.
   - Consequently even with two PCs, the current build can only complete the handshake
     menu; run, jump, shoot, reload, switch weapon, HUD coherence, wall collision and
     RTT/loss/correction logging on both peers cannot be exercised.

**What was executed.** No game run, no network test, no measurement. `08_HIPOTESIS_PRUEBAS.md`
was updated only to record that V-01 is still **not measured** (no invented numbers). No
code, tests, protocol values or `06` files were touched.

**Files touched (documentation-only session).**
- `tareas/fase3/13e_vertical_lan.md` (this Result),
- `02_TAREAS.md` (row `13e` → ⛔, block note, §10 blocks table),
- `08_HIPOTESIS_PRUEBAS.md` (§7 current state),
- `VERSION` and `CHANGELOG.md` of the guide (3.10.33 → 3.10.34, documentation-only per
  `10_VERSIONES.md` §4.3); repo `VERSION`/`GUIDE_VERSION` and `03_CODIGO_MAP.md` unchanged
  because no repo code changed.

**Findings / follow-up (not fixed here, per §6 and §8).**
- **F-13e-1 (blocker, code):** the app gameplay loop has no host/client network session,
  input send (30 Hz), snapshot receive/apply (20 Hz), prediction/reconciliation, event
  validation/application, remote player state or `net-stats` correction log. This needs a
  new implementation task allowed to touch `crates/openstrike/src/main.rs`,
  `crates/openstrike/src/ui/multiplayer_screen.rs` and `crates/openstrike-net/**`
  (or equivalent), before `13e` can be run. It is not a "design failure" of the protocol;
  the protocol/core pieces exist and are tested headlessly. **Follow-up:** opened as task
  `13e-1` (`tareas/fase3/13e-1_app_network_loop.md`) on 2026-12-23.
- **F-13e-2 (environment):** a real 2-PC LAN (Windows 10 host + Windows 7 SP1 x64 client
  for the `W7-1` LAN step) and a human to capture logs/video/correction stats are required.
- **F-13e-3 (bookkeeping):** §7 allows only this card and `08_HIPOTESIS_PRUEBAS.md`, while
  §13 and board rule 4 require the board row/note and version bookkeeping on close. The
  session followed board rule 4 and `10_VERSIONES.md` §4.3 as documentation-only edits.
- **Build to test once unblocked:** the current green main artifact is
  `v0.0.63_2026-12-23_run-51226099862` (the same build must be used on both PCs), but it
  lacks the gameplay wiring above, so it cannot satisfy V-01.

**Report**

```text
TASK: 13e — LAN vertical slice, 2 players
STATUS: blocked
WHAT WAS DONE: Code inspection confirmed the app has handshake-only multiplayer wiring and no
in-game network loop; the required real 2-PC LAN/Windows 7 environment is also absent.
Documented the block; no criterion verified, no measurement taken.
FILES: tareas/fase3/13e_vertical_lan.md, 02_TAREAS.md, 08_HIPOTESIS_PRUEBAS.md,
VERSION (guide), CHANGELOG.md (guide)
TESTS: none executed (manual V-01 not run; no local toolchain)
CI: not triggered (no repo changes); latest main CI 51330318492 was in progress at check
BUILD: n/a
VERSIONS: guide 3.10.34 · repo 0.0.63+edc0cda · builds-layout 1
FINDINGS: F-13e-1 missing in-game network wiring (outside §7); F-13e-2 missing 2-PC LAN/Win7
environment; F-13e-3 §7 vs §13/board bookkeeping scope conflict
NEXT: user decision — open an implementation task for the app/net gameplay wiring and provide
the 2-PC LAN (Win10 host + Win7 client) for V-01; do not start another task
```

