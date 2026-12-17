# 12c — Multiplayer menu

## 1. Identification

- ID: `12c` · Phase 2 · Status: ✅ done (repo `0.0.53`, 2026-12-17)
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

## 16. Result

```text
RESULT  12c — done
COMMITS  7cad40d (12c: multiplayer menu, 0.0.53), f7e3b11 (12c: gl_smoke menu index)
CI       50107753719 — green in all jobs (fmt, clippy, Tests Linux/Windows, Miri, ASan,
         no-alloc, deny, fuzz-smoke, gl-smoke, version-check, win7-build import gate,
         wine-smoke, legacy-c). First run 50106404004 (red: GL smoke + ASan) fixed in f7e3b11
FILES    crates/openstrike/src/ui/multiplayer_screen.rs (new)
         crates/openstrike/src/ui/menu.rs (MenuAction::Multiplayer, 5 buttons)
         crates/openstrike/src/main.rs (module, keys, Escape, service per frame, draw, logs)
         crates/openstrike/Cargo.toml (openstrike-net + getrandom — outside §7)
         Cargo.lock (getrandom edge — outside §7)
         crates/openstrike/tests/gl_smoke.rs (Credits index 2 → 3 — outside §7)
         ../../openstrikeguia v2/PLAN_MAESTRO_ECC/02_TAREAS.md, 03_CODIGO_MAP.md,
         sistemas/07_HUD_MENUS_AJUSTES.md, CHANGELOG.md, VERSION, this card
TESTS    local: cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test --workspace --offline
         (GNU target) — app bin 39 passed (9 new multiplayer_screen tests, updated menu.rs and
         main.rs tests); whole workspace green
         clippy -p openstrike --bin openstrike --tests: no warning in the changed files
           (pre-existing Windows-only sysinfo lints excluded from the local run; CI clippy runs
           on Linux)
CRITERIA [x] A match can be created and the IP/port/token are visible — Create page shows
             IP, PORT, 32-hex TOKEN and INVITE; test loopback_host_and_client_... asserts
             token length 32 and non-empty invite code
         [x] A client can join by IP/port/token — ClientSession connect from Join page;
             loopback test reaches Accepted/Connected { slot 1..=9 } on both screens
         [x] Errors are shown with a clear message — ConnectionError::message for every
             rejection/error (test every_rejection_and_error_has_a_clear_message); busy port
             and wrong token exercised with real sockets
         [x] The token does not appear in broadcasts or logs — ConnectionLog of host and client
             checked line by line in the loopback test; main.rs logs only IP:port
         [x] The UI does not block the render during the connection — service() uses non-blocking
             ENet polls; test service_does_not_block_when_the_host_is_silent (100 calls < 200 ms)
         [ ] A local test with 2 instances works — loopback test with two screens passes (host
             and client on 127.0.0.1); a manual 2-window run was NOT done (no display session)
         [x] Common Rust gates — local tests green, changed files formatted and clippy clean;
             Linux/Windows CI, win7-build import gate, no_alloc and no unsafe in core: CI run
             50107753719 green (all jobs)
FINDINGS 1. Bookkeeping outside §7: `crates/openstrike/Cargo.toml` adds `openstrike-net` (workspace
            crate) and `getrandom` (0.2, listed in 05_REFERENCIA_LIBS.md for the app and D-19),
            and `Cargo.lock` gains getrandom 0.2.17 + wasi 0.11.1.
         2. The screen is keyboard-only (mouse does not click its buttons); no full text-input
            widget, only letters/digits/`.`/`-` from KeyDown.
         3. The map field is validated as non-empty only; loading a hosted map stays with the
            session tasks (`13b-1`).
         4. `settings.last_ip` / `player_name` are used as defaults but not written back on join.
NOT VERIFIED manual 2-instance window run (no display); the loopback test with two screens is
         the automated evidence.
VERSIONS guide 3.10.23 · repo 0.0.53+f7e3b11 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.53_2026-12-17_run-50107753719
NEXT     13a-4 (headless network test); do NOT start it.
```


