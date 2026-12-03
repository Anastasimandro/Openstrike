# 13a-2 — Host, peers and handshake

## 1. Identification

- ID: `13a-2` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13a-2_host_peers.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Create the ENet host with 10 peers and 2 channels, accept connections with a version/token handshake, reject when there is no slot and disconnect cleanly.

## 3. Context and initial state

- `13a-1` left the transport wrapper compiling. There is no host, peer or handshake.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md` defines the token and the connection order.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\05_CONEXION_NAT_RECONEXION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`

## 5. Dependencies

- `13a-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- The host with `peer_limit = 10` and `channel_limit = 2`, listening on UDP 27015 (configurable port).
- A client host for the local player (the host does not connect to itself over loopback).
- The duplicate-peers setting documented and unchanged by default.
- Handshake `PKT_CONEXION` (52 B): protocol version, 128-bit token, requested slot and name, decoded with a bounds-checked `Reader`.
- Rejections: version, token (constant-time comparison), host full, timeout.
- The service call in the loop never blocks (timeout 0).
- Connect/disconnect with resource release and logs; the token is never logged.
- The transient reconnection slot is reserved and does not occupy a player slot.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\handshake.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs` (the `PKT_CONEXION` type and codec), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\**`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_decode_connection.rs`

## 8. Out of scope

- Sending snapshots/input (`13a-3`/`13b-*`).
- Full reconnection (`13g`).
- The multiplayer menu (`12c`).
- Encryption or strong authentication.
- Changing the default port without a decision.

## 9. Implementation plan

1. Define the connection packet codec in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` with round-trip and fuzz tests.
2. Create the host and the client host; implement the handshake state machine.
3. Implement the rejection reasons and the clean disconnect.

## 10. Acceptance criteria

- [ ] The host listens on UDP 27015 and accepts 1 client.
- [ ] A client with the right token completes the handshake.
- [ ] A wrong token → a clear rejection; a different version → a clear rejection.
- [ ] A full host → a temporary rejection without a crash.
- [ ] Disconnecting releases the peer and its resources.
- [ ] The service call does not block the frame.
- [ ] The token never appears in logs (test).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Loopback tests in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests`; codec unit tests; the fuzz target runs 60 s without a panic.

## 12. Risks and findings

- The peer limit of 10 includes the transient slot; do not confuse it with 10 remote peers.
- The client host must not connect to its own host.
- Keep the token only in memory; never use a service timeout greater than 0 in the loop.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md`: fix the final `PKT_CONEXION` layout.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

