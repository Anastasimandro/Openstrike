# 13a-4 — Headless network test

## 1. Identification

- ID: `13a-4` · Phase 3 · Status: ✅ completed (2026-12-17, repo `0.0.54`)
- File: `tareas/fase3/13a-4_test_headless.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Create a windowless test that creates a host and a client, connects over `127.0.0.1`, exchanges packets on both channels, disconnects, and verifies timeouts and invalid packets; add an interoperability test against the real C ENet 1.3.18.

## 3. Context and initial state

- `13a-3` left the packet API. There is no network test.
- The transport is a Rust port of ENet; a difference from the C library would only show against the C library, so one interoperability test is required (`H-16`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\06_PRUEBAS_Y_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\`

## 5. Dependencies

- `13a-3` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\loopback.rs` without SDL or a window: host and client on `127.0.0.1` with an ephemeral port.
- Connect, send on channels 0 and 1, receive and compare bytes.
- An 8,000 B reliable (fragmented) message.
- A real-time packet over 1,200 B → rejection at the source.
- Clean disconnect and connection timeout.
- Invalid packets (truncated, unknown type, oversize) are discarded and counted, never a panic.
- CI job `net-loopback` on Linux and Windows.
- Interoperability: a small C program built **only inside the CI job** from the pinned official ENet 1.3.18 source (URL + SHA-256 in `ci/pins.env`) acts as the client of the Rust host, exchanging both channels; it is not part of the game and is never shipped.
- Fuzz-smoke over the decoders of `13a-2`/`13a-3`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\**`, `C:\Users\A\Proyectos\Openstrike\ci\pins.env`, `C:\Users\A\Proyectos\Openstrike\ci\interop\**` (the C test client, CI-only), `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`

## 8. Out of scope

- A 10-player test (`V-07`) and performance measurement (`V-12`).
- Visual or gameplay tests.

## 9. Implementation plan

1. Write the loopback test with generous timeouts and an ephemeral port.
2. Add the invalid-packet cases.
3. Add the C interoperability client and its CI job.

## 10. Acceptance criteria

- [ ] The test connects host and client over loopback.
- [ ] The bytes of channel 0 and channel 1 arrive intact.
- [ ] 8,000 reliable bytes arrive complete.
- [ ] 1,201 real-time bytes are rejected.
- [ ] Disconnection is detected; invalid packets are discarded without a panic.
- [ ] The interoperability test passes against C ENet 1.3.18 (H-16).
- [ ] The test exits with code 0 and CI runs it on Linux and Windows.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- The `net-loopback` job; the interoperability job.

## 12. Risks and findings

- A network test can be flaky: use generous timeouts and an ephemeral port; no long sleeps, service the host in a loop.
- If a CI runner forbids loopback, document it and run the test locally with authorisation.
- The C client exists only in CI and uses a checksummed source download.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `08_HIPOTESIS_PRUEBAS.md`: H-16 evidence.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- **Status:** ✅ done — 2026-12-17, repo `0.0.54`, guide `3.10.24`.
- **Files:** `crates/openstrike-net/tests/loopback.rs` (new), `crates/openstrike-net/tests/decoder_smoke.rs`
  (new), `crates/openstrike-net/tests/interop.rs` (new), `ci/interop/enet_client.c` (new),
  `ci/pins.env` (`ENET_SRC_TARBALL_URL`), `.github/workflows/ci.yml` (`net-loopback`,
  `net-interop`, summary gate).
- **Tests:** `cargo test -p openstrike-net --locked` on the `x86_64-pc-windows-gnu` target of
  the pinned `nightly-2026-10-14` — 35 tests green: 9 unit tests, 2 `decoder_smoke`,
  9 `handshake_loopback`, 1 `interop` (with a local C build of ENet 1.3.18 passed in
  `ENET_INTEROP_CLIENT`), 6 `loopback`, 8 `packet_api`. Clippy
  `-p openstrike-net --all-targets -- -D warnings` clean; `rustfmt --check` clean on the new
  files.
- **Criteria:** loopback connect ✅; channels 0 and 1 bytes intact ✅; 8,000 B reliable
  complete ✅; 1,201 B real-time rejected ✅; disconnect detected and invalid packets discarded
  and counted without panic ✅; C ENet 1.3.18 interop passed locally and in the `net-interop`
  CI job ✅; CI `net-loopback` on Linux and Windows ✅ (see the board note for the run id).
- **Findings:** `fuzz/**` is outside §7, so no new libFuzzer target was added; the existing
  `fuzz_decode_connection` stays in `fuzz-smoke` and `decoder_smoke.rs` covers the `13a-2`/
  `13a-3` decoders in the `net-loopback` job. `tests/interop.rs` returns early when
  `ENET_INTEROP_CLIENT` is unset, because the C client exists only in `net-interop`. H-08
  (RSS with 10 peers) remains with `V-12`.
- **Commit:** `37081b9` (code, versions and docs) plus the CI record commit.
- **CI:** run `50141741981` — all jobs green, including `Net loopback (ubuntu-latest)`,
  `Net loopback (windows-latest)` and `Net interop (C ENet 1.3.18)`.
- **BUILD:** `C:/Users/A/Proyectos/openstrike-juego/v0.0.54_2026-12-17_run-50141741981`.

