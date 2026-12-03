# 13e — LAN vertical slice, 2 players

## 1. Identification

- ID: `13e` · Phase 3 · Status: ⬜ pending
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

