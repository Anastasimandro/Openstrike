# 17 — Radio

## 1. Identification

- ID: `17` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/17_radio.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement the quick radio messages (a command menu) with text and sound, sent as a reliable event and rate-limited.

## 3. Context and initial state

- `7b` leaves the HUD; `13d-1` leaves events. There is no radio or voice chat.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\events.rs`

## 5. Dependencies

- `7b` ✅.
- `13d-1` ✅.
- `M-8` ✅ (Rust port of the legacy `6a`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A radio menu with keys or wheel.
- A closed list of messages (at least 8): enemy spotted, need backup, go A, go B, cover me, wait, yes, no.
- Sent as `PKT_EVENTO` type `RADIO` with a `u8 message`.
- Text in the HUD and a short non-positional sound.
- A rate limit (for example 1 message every 2 s).
- Only the host relays to everyone; the client does not broadcast directly.
- No voice or microphone.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\radio.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\radio_menu.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\radio.rs`

## 8. Out of scope

- Free-text chat.
- Voice over IP.
- Bot commands by radio.
- Translations beyond the messages in the table (English text in v1).
- Encryption.

## 9. Implementation plan

1. Define the message table and the host-side relay and rate limiter.
2. Build the menu and the HUD text.

## 10. Acceptance criteria

- [ ] The menu shows the defined messages.
- [ ] The message reaches all players.
- [ ] It appears in the HUD and sounds.
- [ ] The rate limit is respected.
- [ ] The client cannot broadcast directly.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a loopback test with the host relay.

## 12. Risks and findings

- Radio spam is annoying: a clear limit.
- Radio sounds must not be positioned.
- The text must fit in the HUD without covering the game.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

