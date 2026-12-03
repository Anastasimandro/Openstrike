# 14a — Remote state

## 1. Identification

- ID: `14a` · Phase 3 · Status: ⬜ pending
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

- [ ] Each remote player stores up to 3 snapshots.
- [ ] An old snapshot is discarded.
- [ ] The latest pose is queryable.
- [ ] After 500 ms without data it is marked unstable.
- [ ] No per-frame allocations.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

