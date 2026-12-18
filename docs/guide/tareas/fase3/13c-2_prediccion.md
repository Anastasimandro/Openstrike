# 13c-2 — Local prediction

## 1. Identification

- ID: `13c-2` · Phase 3 · Status: ✅ done (repo `0.0.59`, 2026-12-18)
- File: `tareas/fase3/13c-2_prediccion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Predict the local player's movement by running `tick` with its input and keeping a 128-tick history `{tick, pos, vel, input}` ready for reconciliation.

## 3. Context and initial state

- `13c-1` sends `InputCmd` and keeps a copy; `13b-2` applies input on the host; `M-6` left `tick` at 64 Hz. There is no client prediction or history.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`

## 5. Dependencies

- `13c-1` ✅.
- `13b-2` ✅.
- `M-6` ✅ (Rust port of the legacy `5b`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A ring buffer of 128 entries per client.
- Each entry: `tick`, `pos`, `vel`, `InputCmd`.
- Run `physics::pmove::tick` with the local input at the 64 Hz tick.
- The local render uses the current state without waiting for the host.
- Do not predict damage, death, economy or rounds.
- Overflow detection of the ring without corruption.
- API `Prediction::state_at(tick)` for `13c-3`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\predict.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\predict.rs`

## 8. Out of scope

- Correcting with the host (`13c-3`).
- Interpolating remotes (`14b-1`).
- Changing `tick` or its constants.
- Weapon or grenade prediction.

## 9. Implementation plan

1. Implement the ring with `u32`-wrap-safe lookup.
2. Wire it to `tick` and the input copy of `13c-1`.
3. Test overflow, lookup and determinism against a host-side run.

## 10. Acceptance criteria

- [ ] The local player moves without waiting for the host.
- [ ] The ring keeps 128 ticks and overwrites the oldest.
- [ ] Lookup by tick returns the right entry or "does not exist".
- [ ] No allocation per tick.
- [ ] The `u32` wrap does not break the lookup.
- [ ] A host-side `tick` run over the same inputs gives a bit-identical state (the determinism that reconciliation depends on).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; cross-platform hash of a 128-tick prediction (H-19); no-alloc.

## 12. Risks and findings

- `Renderer::draw_frame(alpha)` ignores alpha; do not depend on it.
- Storing the input is essential for re-simulating.
- If the ring is too short, everything ends in a snap.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

```text
RESULT  13c-2 — done
COMMITS  47b5e84, 5262a28
CI       50253131194 green (all 43 jobs, including fmt, clippy, Tests Linux/Windows,
         no_alloc, Miri, Windows 7 Build and Wine smoke); red run 50251032577 recorded below
FILES    crates/openstrike-core/src/net/predict.rs (new)
         crates/openstrike-core/tests/predict.rs (new)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         .github/workflows/ci.yml (predict in the Miri matrix, bookkeeping outside §7)
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), VERSION (guide), CHANGELOG.md (guide),
         02_TAREAS.md, 03_CODIGO_MAP.md, tareas/fase3/13c-2_prediccion.md
TESTS    cargo clippy -p openstrike-core --all-targets --locked -- -D warnings (local:
         green on x86_64-pc-windows-gnu nightly-2026-10-14)
         rustfmt --check on net/mod.rs, net/predict.rs and tests/predict.rs (green)
         cargo test -p openstrike-core --locked (148 lib tests, 12 predict tests, 7 no_alloc,
         all integration binaries green; golden traces and EXPECTED_TRACE_HASH unchanged)
CRITERIA
[x] 1. The local player moves without waiting for the host
    evidence: test local_player_moves_without_waiting_for_the_host (32 ticks, no host,
    no snapshot; player() moved forward from spawn_ct(0))
[x] 2. The ring keeps 128 ticks and overwrites the oldest
    evidence: test ring_keeps_128_ticks_and_overwrites_the_oldest (130 ticks: len 128,
    overwritten 2, ticks 0 and 1 return None, ticks 2..129 return their entry)
[x] 3. Lookup by tick returns the right entry or "does not exist"
    evidence: test state_at_returns_the_right_entry_or_none (gap, future, never-written
    ticks are None; stored ticks carry their command and state)
[x] 4. No allocation per tick
    evidence: test prediction_allocates_nothing (1,000 cycles of predict + lookups,
    CountingAlloc = 0); existing no_alloc test green (7 passed)
[x] 5. The u32 wrap does not break the lookup
    evidence: test u32_wrap_keeps_lookup_and_order (130 ticks from u32::MAX - 64 across
    the wrap; lookup both sides; duplicate/older tick refused across the wrap)
[x] 6. Host-side tick over the same inputs is bit-identical
    evidence: test host_tick_over_the_same_inputs_is_bit_identical (128 ticks, pos/vel
    bits, on_ground and crouch_height equal every tick) and H-19 hash 0xAAC8_B3A8_9597_99F8
[x] 7. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 50253131194 green in all 43 jobs, Windows 7
    Build and Wine smoke included; no unsafe in core (forbid); no_alloc test green
FINDINGS 1. Red CI run 50251032577 failed only Miri (UB check) (predict): the test imported
         PredictionEntry only for a test gated with cfg(not(miri)), so Miri compiled the
         test binary with -D warnings and stopped on unused_imports. The test now runs
         under Miri too (16 ticks); no assertion changed.
         2. pub mod predict + re-exports in core/src/net/mod.rs and the predict entry in the
         Miri matrix of ci.yml are one-line bookkeeping outside §7 (same pattern as
         13c-1/13b-3).
         3. The app loop (main.rs) is outside §7, so the offline demo does not call
         Prediction yet; the core API is ready for 13c-3 and 13e.
         4. Wish direction convention: InputCmd.wish_x/wish_z are taken as the world-space
         XZ direction and normalised like Look::wish; jump bit 0 is held state and becomes
         the jump edge on the first tick it is set (needed to replay the stored inputs).
NOT VERIFIED End-to-end client prediction inside the app loop (main.rs outside §7) and
         the 2-player manual test (belongs to 13e).
VERSIONS: guide 3.10.29 · repo 0.0.59+5262a28 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.59_2026-12-18_run-50253131194
NEXT     13c-3 (reconciliation, needs 13c-2 ✅ and 13b-3 ✅) — do not start it
```

