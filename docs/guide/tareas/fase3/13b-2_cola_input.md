# 13b-2 — Input queue and application

## 1. Identification

- ID: `13b-2` · Phase 3 · Status: ✅ completed (repo `0.0.56`, 2026-12-17)
- File: `tareas/fase3/13b-2_cola_input.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Receive `InputCmd` from every client, validate and queue them, and apply them in order at the 64 Hz tick, with discard of duplicates/late ones and a missing-input policy.

## 3. Context and initial state

- `13a-3` left the packet API; `13b-1` left the session state. There is no input queue or tick application.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\session.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\wire.rs`

## 5. Dependencies

- `13a-3` ✅.
- `13b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A fixed queue per player (8 `InputCmd`).
- `InputCmd` of 17 B; packet of 18 B; decoded with `Reader`.
- Validation: length, NaN/Inf, `wish` ≤ 1, reserved bits, tick in window, maximum rate 60/s.
- Discard `tick <= last_input_tick` and ticks more than 128 ahead (signed difference for the `u32` wrap).
- Tick application: repeat the last input for up to 4 ticks; then zero movement and the starvation counter.
- Store `last_input_tick` per player for the snapshot.
- Never block the simulation waiting for input.
- Counters of discards by reason.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\input_queue.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\input_queue.rs`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_decode_input.rs`

## 8. Out of scope

- Client prediction (`13c-2`), reconciliation (`13c-3`), snapshots (`13b-3`).
- Lag compensation; changing the 30 Hz/64 Hz frequencies.

## 9. Implementation plan

1. Implement the codec and validation with property tests.
2. Implement the ring queue and the repeat/starvation policy with injected ticks.
3. Add the fuzz target and the counters.

## 10. Acceptance criteria

- [ ] A valid input is applied at the right tick.
- [ ] Duplicates and late inputs are discarded and counted.
- [ ] Out-of-range `wish` is normalised or discarded.
- [ ] Reserved bits and NaN are rejected.
- [ ] After 4 ticks without input, movement stops.
- [ ] The host does not wait for input to simulate.
- [ ] The fuzz target runs 60 s without a panic; no allocation in `apply`.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; `fuzz-smoke`; no-alloc.

## 12. Risks and findings

- The 4-tick repetition is provisional; adjust it in V-03/V-10.
- Never index a received buffer without a bounds check (`Reader` only).
- The local host's input does not go through the network queue.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/03_INPUT_Y_EVENTOS.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

**Commit / CI / build**
- Commit: `121faaf` `13b-2: input queue and application (0.0.56)` on `main`; CI run `50159303563` is green in all jobs (fmt, clippy, Tests Linux/Windows, Miri matrix with `input_queue`, ASan, no-alloc, deny, fuzz-smoke with the 60 s `fuzz_decode_input`, gl-smoke, version-check, win7-build with import gate, wine-smoke, net-loopback Linux/Windows, net-interop, legacy C).
- Build: `C:/Users/A/Proyectos/openstrike-juego/v0.0.56_2026-12-17_run-50159303563`.
- Files: `crates/openstrike-core/src/net/protocol.rs` (edited: `InputCmd`, `InputError`, `INPUT_FLAG_*`, `INPUT_CMD_LEN`), `crates/openstrike-core/src/net/input_queue.rs` (new), `crates/openstrike-core/tests/input_queue.rs` (new), `fuzz/fuzz_targets/fuzz_decode_input.rs` (new); bookkeeping: `crates/openstrike-core/src/net/mod.rs` (`pub mod input_queue;` + re-exports), `fuzz/Cargo.toml` (`[[bin]] fuzz_decode_input`), `.github/workflows/ci.yml` (60 s fuzz step, `input_queue` in the Miri matrix); repo bookkeeping: `VERSION` `0.0.56`, `Cargo.toml`, `CHANGELOG.md`, `GUIDE_VERSION` `3.10.26`; guide bookkeeping: `VERSION` `3.10.26`, `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`, `docs/guide/*`, this card.

**Implementation**
- `InputCmd` is 17 B (`tick` u32, `wish_x`/`wish_z` f32, `yaw`/`pitch` i16, `flags` u8) and the `PKT_INPUT` packet is 18 B, decoded and encoded field by field with `Reader`/`Writer`.
- `InputQueues` keeps a fixed 8-command queue for each remote slot (1–9). Validation rejects malformed packets, NaN/Inf, wish length > 1, reserved bits 6–7, a tick equal to (duplicate) or older than (late) the last accepted tick, a tick more than 128 ahead (wrapping signed difference) and more than 60 commands in a 64-tick window; each discard is counted per slot in `InputCounters`.
- `apply_tick` pops the oldest command, repeats the last applied one for 4 ticks and then returns zero wish and zero flags with the orientation kept and counts the starvation. It never blocks: an empty slot returns a neutral command at once. `last_input_tick(slot)` holds the last applied client tick for the snapshot of `13b-3`.
- Out-of-range wish is discarded (not normalised), as allowed by `03_INPUT_Y_EVENTOS.md` §5. The rate window is anchored on `host_tick` and counted only for accepted commands; a fixed window of 64 ticks is TUNING because the doc gives only the 60/s cap.

**Tests (local, pinned `nightly-2026-10-14` GNU host)**
- `cargo test -p openstrike-core --locked --test input_queue`: 11 passed.
- `cargo test -p openstrike-core --locked --lib net::input_queue`: 3 passed.
- `cargo test -p openstrike-core --locked --release --test no_alloc`: 7 passed.
- `cargo clippy -p openstrike-core --all-targets --locked -- -D warnings`: clean (manifest warnings only); `rustfmt --check` on the touched files: clean.
- Miri, Linux/Windows CI and `fuzz-smoke` (`fuzz_decode_input` 60 s): see the CI run.

**Findings**
- `core/src/net/mod.rs`, `fuzz/Cargo.toml` and `.github/workflows/ci.yml` are outside §7 (one-line module/re-export, bin entry, fuzz step and Miri matrix entry, same practice as earlier tasks).
- The `miri` matrix still does not list the `session` integration binary of `13b-1`; this session added only `input_queue`.
- The local host's input does not go through the network queue (`remove_player` and `apply_tick` are per slot for future wiring).
- No value of `06`, no invariant, tick rate or frequency moved.

**Next**
- `13b-3` (snapshots and `lastInputTick`, needs `13b-2` ✅ and `D-15`). Do not start it in this session.

