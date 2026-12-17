# 13b-1 — Session, slots and join/leave

## 1. Identification

- ID: `13b-1` · Phase 3 · Status: ✅ done (2026-12-17, repo `0.0.55`)
- File: `tareas/fase3/13b-1_sesion_slots.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Maintain the host's session state: slots 0–9, connected players, CT/T teams, spawn, join and leave, with the host as the only authority.

## 3. Context and initial state

- `13a-2` left host, peers and handshake; `M-4` left zones and spawns. There is no session player state.
- `8e` may be in the same wave; use a default HP if it does not exist yet.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\01_ARQUITECTURA.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\zones.rs`

## 5. Dependencies

- `13a-2` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `SessionPlayer`: id, name, team, peer, connected, alive, slot.
- Slot 0 = host; 1–9 = remote.
- Assignment of a free slot when the handshake completes.
- Spawn in the CT/T zone according to the team.
- Join: initial state, name, team, announcement to everyone.
- Leave: release the slot, notify, clean up entities.
- At most 10 real players; the transient slot is separate.
- A query API for snapshots, the HUD and bots.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\session.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\session_glue.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\session.rs`

## 8. Out of scope

- The input queue (`13b-2`), snapshots (`13b-3`), reconnection (`13g`).
- Economy/rounds (`10*`); host migration.

## 9. Implementation plan

1. Model the session as a pure state machine in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (no sockets).
2. Add the glue that maps transport events to session transitions.
3. Write the join/leave/full tests.

## 10. Acceptance criteria

- [ ] The host occupies slot 0.
- [ ] Each client receives a unique slot 1–9.
- [ ] The spawn corresponds to the team.
- [ ] Leaving releases the slot and notifies.
- [ ] No more than 10 real players are exceeded.
- [ ] The transient slot does not occupy a player slot.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc for the session queries.

## 12. Risks and findings

- Do not confuse a peer with a player.
- The team must be stable during the round; the side swap belongs to `10a`.
- If `8e` does not exist, initialise HP/armour with default values and document it.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/01_ARQUITECTURA.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

**Files**
- `crates/openstrike-core/src/net/session.rs` (new): pure host session state.
- `crates/openstrike-core/src/net/mod.rs` (bookkeeping outside §7): `pub mod session;` and re-exports.
- `crates/openstrike-net/src/session_glue.rs` (new): handshake ↔ session glue and loopback tests.
- `crates/openstrike-net/src/lib.rs` (bookkeeping outside §7): `pub mod session_glue;` and re-exports.
- `crates/openstrike-core/tests/session.rs` (new): integration tests.
- Repo bookkeeping: `VERSION` `0.0.55`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `GUIDE_VERSION` `3.10.25`.
- Guide bookkeeping: `VERSION` `3.10.25`, `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`, this card.

**Implementation**
- `Session` holds 10 player slots: slot 0 is the host (`peer: None`), slots 1–9 are remote players; the 10th remote join is `SessionError::HostFull`. The transient `ENet` slot is not modelled and never occupies a player slot.
- `SessionPlayer` carries id, validated name (`FixedStr<31>`), team, peer, connected, alive, slot, initial spawn and the `Health` of `8e` (full HP, no armour).
- Join honours a free requested slot 1–9 (else the first free one), balances teams (host CT, ties CT, existing teams never change) and cycles the spawn list of its team in the map of `M-4`; a map without a spawn for the team refuses the join (`NoSpawn`).
- Leave releases the slot, removes the entity from every query and queues `SessionEvent::Left`; join queues `SessionEvent::Joined`. The queue is fixed (16 entries); overflow is counted in `events_dropped()`.
- `SessionGlue` mirrors the accepted/departed remote players of `HostSession` into `Session` after every non-blocking `service`; pending handshakes take only the transient slot. `pop_event()` exposes the announcements for the reliable broadcast of `13d-1`.

**Tests (local, pinned `nightly-2026-10-14` GNU host)**
- `cargo test -p openstrike-core --test session --test no_alloc --lib --locked`: lib 134 passed, `session` 9 passed, `no_alloc` 7 passed.
- `cargo test -p openstrike-net --lib --locked`: 13 passed (4 new `session_glue` loopback tests).
- `cargo clippy -p openstrike-core -p openstrike-net --all-targets --locked -- -D warnings`: clean (manifest warnings only).
- Miri and Linux/Windows CI: see the CI run below.

**Findings**
- One-line module declarations and re-exports in `core/src/net/mod.rs` and `net/src/lib.rs` are outside §7 (same practice as earlier tasks).
- `HostSession` of `13a-2` exposes no raw send, so the join/leave announcement is queued in `Session` as `SessionEvent`; the reliable event packet format belongs to `13d-1`.
- No value of `06`, no invariant, tick rate or frequency moved.

**CI / build**
- CI run `50152221508` on `09bc3b4` is green in all 40 jobs (fmt, clippy, Tests Linux/Windows, Miri matrix, ASan, no-alloc, deny, fuzz-smoke, gl-smoke, version-check, win7-build, wine-smoke, net-loopback Linux/Windows, net-interop).
- First run `50150334727` on `53f0fda` failed only `Lint (clippy)` (three test lints in `tests/session.rs`: `needless_range_loop` and two `useless_conversion`); fixed in `09bc3b4`.
- Build: `C:/Users/A/Proyectos/openstrike-juego/v0.0.55_2026-12-17_run-50152221508`.
- Finding: the `miri` matrix of `ci.yml` lists 22 binaries and does not include the new `tests/session` integration binary (the `lib` Miri job runs the session unit tests); `ci.yml` is outside §7.

**Next**
- `13b-2` (input queue and application, needs `13a-3` ✅ and `13b-1` ✅). Do not start it in this session.

