# 14b-1 — Remote interpolation

## 1. Identification

- ID: `14b-1` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/14b-1_interpolacion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Interpolate position and angles of remote players between two snapshots with a ~100 ms render delay, without extrapolating and with its own render time independent of the local alpha.

## 3. Context and initial state

- `14a` stores 2–3 snapshots per remote. `Renderer::draw_frame(alpha)` ignores `alpha`. There is no remote interpolation.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\remote.rs`

## 5. Dependencies

- `14a` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Remote render time = `latest_server_tick − delay`.
- Initial delay 100 ms (provisional, H-05).
- Linear position interpolation.
- Angular interpolation along the shortest path.
- No extrapolation: if the next snapshot is missing, keep the last pose.
- Do not use the local renderer's `alpha`.
- Computation consistent with 64 Hz ticks and the `u32` wrap.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\interpolate.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\interpolate.rs`

## 8. Out of scope

- Extrapolation; lag compensation.
- MD2 models (`14b-2`).
- Changing the delay without measurement; touching the local renderer's alpha.

## 9. Implementation plan

1. Implement the pure interpolation functions with fractional ticks.
2. Implement the render-time clock from the snapshot ticks.

## 10. Acceptance criteria

- [ ] The interpolated position is continuous between snapshots.
- [ ] Angles rotate along the shortest path (including across ±180°).
- [ ] Without a next snapshot nothing is extrapolated.
- [ ] With 20 Hz snapshots the movement looks smooth.
- [ ] No per-frame allocations.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a property test for the wrap and the angle seam.

## 12. Risks and findings

- A 100 ms delay adds visual latency; measure it in V-08/V-09.
- At 20 Hz the interpolation needs at least 50 ms of margin.
- A badly handled tick wrap produces interpolation jumps.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

