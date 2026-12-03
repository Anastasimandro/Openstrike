# 12c — Multiplayer menu

## 1. Identification

- ID: `12c` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/12c_menu_multiplayer.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add the menu to create a match (host) or join by IP/port, show the connection state and errors, with no discovery server or NAT punch.

## 3. Context and initial state

- `12b` left the main menu; `13a-3` left the send/receive API and the basic handshake. `13e` validates 2 players on LAN but may come later.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\menu.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`

## 5. Dependencies

- `12b` ✅.
- `13a-3` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A "Multiplayer" screen with two actions: Create match and Join.
- Create: name, port, map; shows the token/IP to share.
- Join: IP/hostname, port, token, name.
- States: connecting, connected, error, host full, timeout.
- An optional invite code that **identifies** the session and does not authenticate.
- The token is not shown in logs or broadcasts.
- Clear error messages and manual retry.
- No server list and no NAT punch.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\multiplayer_screen.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\menu.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`

## 8. Out of scope

- Implementing the transport (`13a-*`), the handshake (`13a-2`) or reconnection (`13g`).
- A discovery server, server list, UPnP/NAT punch.
- Encryption or accounts.

## 9. Implementation plan

1. Read the transport API and the connection states of `multiplayer/05`.
2. Build the two screens and the state display.
3. Map each rejection reason to a message.

## 10. Acceptance criteria

- [ ] A match can be created and the IP/port/token are visible.
- [ ] A client can join by IP/port/token.
- [ ] Errors are shown with a clear message.
- [ ] The token does not appear in broadcasts or logs (a test greps the logs).
- [ ] The UI does not block the render during the connection.
- [ ] A local test with 2 instances works.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Pure tests of the screen state machine; the loopback test of `13a-4` reused; manual 2-instance test.

## 12. Risks and findings

- Do not promise Internet connection without port forwarding.
- The menu must not implement duplicated network logic.
- The token is secret: do not persist it by default.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

