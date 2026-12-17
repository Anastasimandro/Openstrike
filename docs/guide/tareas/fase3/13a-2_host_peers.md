# 13a-2 — Host, peers and handshake

## 1. Identification

- ID: `13a-2` · Phase 3 · Status: ✅ done (2026-12-17, repo `0.0.51`)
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

- [x] The host listens on UDP 27015 and accepts 1 client.
      evidence: `handshake_loopback::host_listens_on_default_port_and_accepts_one_client` (host on `DEFAULT_PORT` 27015, one client accepted in slot 2) and `transport::tests::constructs_and_drops_default_transport` — green locally on the pinned nightly (`x86_64-pc-windows-gnu`).
- [x] A client with the right token completes the handshake.
      evidence: `handshake_loopback::host_listens_on_default_port_and_accepts_one_client` and `full_host_rejects_temporarily_without_a_crash` (9 clients accepted) — green locally on the pinned nightly (`x86_64-pc-windows-gnu`).
- [x] A wrong token → a clear rejection; a different version → a clear rejection.
      evidence: `handshake_loopback::wrong_token_is_rejected_and_never_logged` (`ConnectionStatus::TokenInvalid`) and `handshake_loopback::different_protocol_version_is_rejected` (`ConnectionStatus::VersionIncompatible`) — green locally.
- [x] A full host → a temporary rejection without a crash.
      evidence: `handshake_loopback::full_host_rejects_temporarily_without_a_crash` (9 players + 1 rejection `HostFull`, host keeps serving) — green locally.
- [x] Disconnecting releases the peer and its resources.
      evidence: `handshake_loopback::disconnecting_releases_the_peer_and_its_slot` (player_count 0, slot free, disconnect counter, logs) — green locally.
- [x] The service call does not block the frame.
      evidence: `handshake_loopback::service_call_does_not_block_the_frame` (500 idle host+client service calls under 1 s; `Host::service` has no timeout parameter in `rusty_enet` 0.4.0) — green locally.
- [x] The token never appears in logs (test).
      evidence: `handshake_loopback::wrong_token_is_rejected_and_never_logged` (host and client `ConnectionLog` checked for the ASCII token) and `net::protocol::tests::token_comparison_is_constant_time_and_debug_is_redacted` (`Token(..)` Debug) — green locally.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.
      evidence: local `cargo +nightly-2026-10-14-x86_64-pc-windows-gnu clippy -p openstrike-core -p openstrike-net --all-targets --locked -- -D warnings` clean; `rustfmt --check` on all touched/new files clean; `openstrike-core` keeps `#![forbid(unsafe_code)]`; CI result and `no_alloc` recorded in §16 after the push.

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

## 16. Result

```text
RESULT  13a-2 — done
COMMITS  b471622 (13a-2: host, peers and PKT_CONEXION handshake (0.0.51))
CI       50083754791 — green in all jobs (Linux, Windows, fmt, clippy, deny, fuzz-smoke with
         fuzz_decode_connection 60 s, win7-build import gate, wine-smoke, Miri, ASan, no-alloc)
FILES    crates/openstrike-core/src/net/mod.rs (new, outside §7)
         crates/openstrike-core/src/net/protocol.rs (new)
         crates/openstrike-core/src/lib.rs (one line: pub mod net;)
         crates/openstrike-net/src/transport.rs (extended)
         crates/openstrike-net/src/handshake.rs (new)
         crates/openstrike-net/src/lib.rs (pub mod handshake; + re-exports)
         crates/openstrike-net/tests/handshake_loopback.rs (new)
         fuzz/fuzz_targets/fuzz_decode_connection.rs (new) + 3 corpus seeds
         fuzz/Cargo.toml ([[bin]] entry), .github/workflows/ci.yml (60 s fuzz-smoke step)
         repo: VERSION 0.0.51, GUIDE_VERSION 3.10.21, Cargo.toml, Cargo.lock, CHANGELOG.md, docs/guide copy
         guide: VERSION 3.10.21, CHANGELOG.md, 02_TAREAS.md, 03_CODIGO_MAP.md,
         multiplayer/05_CONEXION_NAT_RECONEXION.md, this card
TESTS    net::protocol::tests (10 unit tests)
         transport::tests (3 existing unit tests)
         handshake_loopback (9 loopback integration tests)
         local: cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test -p openstrike-net --locked — 12 passed
         local: cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test -p openstrike-core --lib net::protocol — 10 passed
         local: clippy -p openstrike-core -p openstrike-net --all-targets --locked -- -D warnings — clean
         local: cargo +nightly-2026-10-14-x86_64-pc-windows-gnu test -p openstrike-core --test no_alloc --locked — 7 passed
         CI: run 50083754791 on b471622 — all jobs green, including fuzz-smoke (fuzz_decode_connection 60 s)
CRITERIA all checked (§10 local evidence plus CI run 50083754791 for the common Rust gates, no_alloc and fuzz-smoke)
FINDINGS 1. One-line bookkeeping outside §7: net/mod.rs, pub mod net; in core/src/lib.rs,
            pub mod handshake; + re-exports in net/src/lib.rs, the fuzz bin entry, corpus
            and ci.yml fuzz step (04_REFERENCIA_C99.md §12 requires the 60 s smoke step).
         2. The token generator (getrandom, D-19) and real player slots stay with 13b-1;
            this task takes the expected Token from the caller and checks it in constant time.
         3. Logs use the fixed internal ConnectionLog (32 lines) instead of the log crate,
            so openstrike-net gains no dependency.
         4. rusty_enet 0.4.0 Host::service has no timeout parameter; it polls the
            non-blocking socket and returns Ok(None), proven by the non-blocking test.
         5. The local machine has no working MSVC link.exe; local runs used the installed
            nightly-2026-10-14-x86_64-pc-windows-gnu toolchain. cargo-fuzz is not installed,
            so the 60 s fuzz run is verified by CI fuzz-smoke.
NOT VERIFIED full workspace build and tests (SDL app) locally; cargo fuzz run locally; Linux-specific jobs (CI is the verdict).
VERSIONS guide 3.10.21 · repo 0.0.51+b471622 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.51_2026-12-17_run-50083754791
NEXT     13a-3 (send/receive packet API); do NOT start it.
```
