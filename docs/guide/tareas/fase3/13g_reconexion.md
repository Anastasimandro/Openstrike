# 13g — Basic reconnection

## 1. Identification

- ID: `13g` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13g_reconexion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Allow a disconnected player to recover its slot and session state within 30 s with the same token and name, or enter as spectator/new if the reservation expired.

## 3. Context and initial state

- `13e` validates 2 players on LAN; `13b-1` leaves session and slots. There is no slot reservation or reconnection. There is no host migration (D-21).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\01_ARQUITECTURA.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\session.rs`

## 5. Dependencies

- `13e` ✅.
- `13b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A 30 s slot reservation (provisional, H-10), counted in ticks.
- Identification by session token + exact name (constant-time token comparison).
- Recovery of slot and session state (team, round stats).
- Entry as a spectator if the round is active.
- The ENet transient slot used during the attempt.
- Expiry → free slot.
- No host migration.
- Clear client messages.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\session.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\session_glue.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\reconnect.rs`

## 8. Out of scope

- Host migration; encryption or strong authentication.
- Persisting the session on disk; automatic reconnection in a loop.
- Changing the 30 s window without measurement.

## 9. Implementation plan

1. Extend the session state machine with a "reserved" state and a tick-based expiry.
2. Wire the transient slot in the glue.
3. Test inside/outside the window and with a wrong token/name.

## 10. Acceptance criteria

- [ ] Within 30 s it recovers slot and team.
- [ ] After 30 s it enters as new or as a spectator.
- [ ] A different token/name does not recover the slot.
- [ ] The transient slot is released when the attempt ends.
- [ ] The rest of the players are not blocked.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; manual V-11.

## 12. Risks and findings

- 30 s is provisional; measure in V-11.
- Reconnecting mid-round with an advantage is a risk: enter as a spectator.
- A malicious client may try to impersonate with a leaked token; without encryption there is no real protection (documented).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

