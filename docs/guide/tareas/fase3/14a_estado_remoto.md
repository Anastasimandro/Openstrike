# 14a — Remote state

## 1. Identification

- ID: `14a` · Phase 3 · Status: ✅ done (repo `0.0.63`, 2026-12-23)
- File: `tareas/fase3/14a_estado_remoto.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Keep on the client the state of the other players from the snapshots — position, velocity, angles, HP, flags and team — with a buffer of 2–3 snapshots per player ready to interpolate.

## 3. Context and initial state

- `13b-3` leaves snapshots; `8e` leaves HP and death; `13b-1` leaves teams. There is no representation of remote players.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\snapshot.rs`

## 5. Dependencies

- `13b-3` ✅.
- `8e` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `RemotePlayer` with a circular buffer of 3 snapshots.
- Fields: `server_tick`, `pos`, `vel`, `yaw`, `pitch`, `hp`, `flags`, `alive`.
- Insertion ordered by tick; duplicates/old ones discarded.
- Interpolation deferred to `14b-1`: here it is only stored.
- State frozen after ~500 ms without data and an unstable-connection mark.
- API `RemotePlayer::pose_at(tick)`.
- No per-frame allocations.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\remote.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\remote.rs`

## 8. Out of scope

- Interpolating or extrapolating (`14b-1`).
- MD2 models (`14b-2`).
- Predicting remotes; changing the snapshot format; lag compensation.

## 9. Implementation plan

1. Implement the ring with tick-ordered insertion and wrap-safe comparison.
2. Implement the freeze/unstable logic with injected time.

## 10. Acceptance criteria

- [x] Each remote player stores up to 3 snapshots.
- [x] An old snapshot is discarded.
- [x] The latest pose is queryable.
- [x] After 500 ms without data it is marked unstable.
- [x] No per-frame allocations.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc.

## 12. Risks and findings

- Interpolation needs two snapshots surrounding the render time.
- The slot order does not guarantee the temporal order; order by tick.
- The `u32` wrap affects the tick comparison.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

```text
RESULT  14a — done
COMMITS  c9d0afa
CI       51226099862 green (all 47 jobs, including fmt, clippy, Tests Linux/Windows,
         no_alloc, Miri with remote, fuzz-smoke, Windows 7 Build and Wine smoke)
FILES    crates/openstrike-core/src/net/remote.rs (new)
         crates/openstrike-core/tests/remote.rs (new)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         .github/workflows/ci.yml (Miri matrix entry, bookkeeping outside §7)
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), VERSION (guide), CHANGELOG.md (guide),
         02_TAREAS.md, 03_CODIGO_MAP.md, multiplayer/04_SNAPSHOTS_PREDICCION.md,
         tareas/fase3/14a_estado_remoto.md
TESTS    cargo clippy -p openstrike-core --all-targets --locked -- -D warnings (local:
         green on x86_64-pc-windows-gnu nightly-2026-10-14)
         cargo fmt --all -- --check (green)
         cargo test -p openstrike-core --locked (local: all core tests green,
         including 6 remote tests)
         cargo test -p openstrike-core --locked --release --test no_alloc (local:
         7 passed, release profile)
CRITERIA
[x] 1. Each remote player stores up to 3 snapshots
    evidence: test stores_three_snapshots_and_queries_latest_pose (three records,
    len 3, fields pos/vel/yaw/pitch/hp/flags/alive preserved) and
    test old_and_duplicate_snapshots_are_discarded (fourth tick keeps newest three)
[x] 2. An old snapshot is discarded
    evidence: test old_and_duplicate_snapshots_are_discarded (tick 9 after 10 and
    tick 19 after 20/30/40 rejected, buffer and last_data_ms unchanged; duplicate
    ticks rejected) and test tick_wrap_is_ordered (tick u32::MAX-2 older than
    u32::MAX-1 rejected)
[x] 3. The latest pose is queryable
    evidence: test stores_three_snapshots_and_queries_latest_pose (latest() gives
    tick 120 with all fields; pose_at(120) and pose_at(200) give the same pose;
    pose_at(115) gives stored tick 110 without interpolation; pose_at(99) clamps
    to oldest 100)
[x] 4. After 500 ms without data it is marked unstable
    evidence: test stale_player_freezes_and_is_marked_unstable_after_500_ms
    (advance_time(1_499) stays stable; advance_time(1_500) sets is_unstable and
    is_frozen, latest pose unchanged; older snapshot does not clear; newer
    accepted snapshot clears and restarts; 2_099 stable, 2_100 unstable)
[x] 5. No per-frame allocations
    evidence: test remote_operations_do_not_allocate (record, advance_time,
    pose_at, latest, snapshots, accessors and discards over 1,000 cycles at 0
    heap allocations; Miri uses 8 cycles)
[x] 6. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 51226099862 green in all 47 jobs
    (Format, Lint, Tests Linux/Windows, Windows 7 Build and Wine smoke, Miri with
    remote); no unsafe in core (forbid); no_alloc test green (7 passed, release);
    remote_operations_do_not_allocate (1,000 cycles, 0 allocations; Miri 8 cycles)
FINDINGS 1. `pub mod remote;` + re-exports in core/src/net/mod.rs and the
         `remote` entry in the Miri matrix of ci.yml are bookkeeping outside §7
         (same pattern as 13d-1/13d-2 and earlier tasks).
         2. Team is not a snapshot field (`13b-3` wire unchanged); team/slot
         identity stays with `Session` of `13b-1`. `alive` is derived at record
         time as `hp > 0` (`8e`).
         3. Insertion is sorted by wrap-safe `u32` tick: duplicate ticks, states
         older than the oldest stored tick and invalid PlayerStates are discarded;
         an out-of-order tick inside the window is inserted in tick order and a
         full ring drops the oldest entry.
         4. `pose_at(tick)` returns the newest stored snapshot with
         `server_tick <= tick`, clamping to oldest/newest outside the window (no
         interpolation or extrapolation; 14b-1 blends). Frozen and unstable share
         one flag because v1 does not extrapolate; an empty player is never marked
         unstable; a discarded snapshot does not refresh injected time.
         5. Core module only: wiring into the client loop/renderer (main.rs,
         Renderer) stays outside §7 and belongs to 13e/14b-1.
NOT VERIFIED Local Miri was not run (CI Miri jobs cover the remote binary and the
          lib); renderer/game-loop wiring and interpolation/extrapolation (belong
          to 13e/14b-1).
VERSIONS: guide 3.10.33 · repo 0.0.63 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.63_2026-12-23_run-51226099862
NEXT     13e (LAN vertical slice, needs 13c-3 ✅, 13d-2 ✅ and 14a ✅); 14b-1
         needs 14a ✅ but stays after 13e in board order — do not start it
```


