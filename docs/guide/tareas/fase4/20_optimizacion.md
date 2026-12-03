# 20 — Final optimisation

## 1. Identification

- ID: `20` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/20_optimizacion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Measure and optimise real performance on the target hardware (i3-330M, GeForce 310M, 4 GB) until the V-12 budgets are met, without changing the design or cutting functionality.

## 3. Context and initial state

- All the functional tasks of the game are implemented. V-12 measures the current state and marks the bottlenecks. There has been no profile-guided optimisation round.
- H-13 (Rust vs C), H-17 (RSS) and H-18/H-19 provide the starting measurements.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\09_DISTRIBUCION_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\06_PRUEBAS_Y_RENDIMIENTO.md`

## 5. Dependencies

- All functional tasks ✅.
- Milestone `V-12` (measurements on the target hardware) recorded.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Profile CPU and GPU on the target hardware.
- Reduce draw calls in the map and model rendering.
- Review allocations per frame and per tick (the `no_alloc` tests must stay green).
- Adjust LOD/visibility if feasible without changing the design.
- Measure again and compare before/after.
- Document every change with its gain.
- No cutting of maps, players or v1 functionality.

## 7. Allowed files

- Any file of `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`/`C:\Users\A\Proyectos\Openstrike\crates\openstrike` justified by a measurement; each change is listed in the Result section.
- `C:\Users\A\Proyectos\Openstrike\Cargo.toml` (release profile only, justified by a measurement)

## 8. Out of scope

- Changing GL 2.1/GLSL 1.20 for another pipeline.
- Cutting functionality or maps.
- Adding threads or SIMD without a measurement that justifies it.
- Changing `06`.
- Distribution (`REL-01`).

## 9. Implementation plan

1. Record the baseline on the target hardware with the template of `08`.
2. Find the top bottleneck; change one thing; measure; keep or revert.
3. Repeat until the budgets are met or a documented limit is reached.

## 10. Acceptance criteria

- [ ] Stable 60 FPS on the target hardware (or a documented limit).
- [ ] CPU < 80 % and RAM/VRAM within budget.
- [ ] Traffic < 2 Mbit/s per client (provisional reference).
- [ ] Every change has a before/after measurement.
- [ ] No v1 functionality was cut.
- [ ] The Windows 7 build and its import gate still pass.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- V-12 repeated before and after; the CI pipeline green.

## 12. Risks and findings

- Optimising without measuring can make things worse.
- The 310M is the real limit; do not promise 60 FPS if the hardware does not reach it.
- A compiler-flag change must be justified; never `target-cpu=native`.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `08_HIPOTESIS_PRUEBAS.md`: V-12 and H-02/H-17 results.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

