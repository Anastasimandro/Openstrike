# 9a — Grenade physics

## 1. Identification

- ID: `9a` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/9a_granadas_fisica.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Simulate the flight and bounce of the six grenades with reduced gravity and a bounce coefficient, in a fixed array, without effects or damage yet.

## 3. Context and initial state

- `M-5`/`M-6` left map collision and ramps. There is no grenade entity. `06` defines gravity 0.5× and bounce 0.45.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`

## 5. Dependencies

- `M-6` ✅ (Rust port of the legacy `5b`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Grenade` with position, velocity, type, timer and state.
- A fixed array of 16 active grenades.
- Gravity `SV_GRAVITY * 0.5` and bounce 0.45, according to `06`.
- Map collision reusing the collision module and the broadphase.
- Six types: HE, flash, smoke, molotov, incendiary, decoy.
- Throw from the camera with an initial direction/velocity.
- Physics tick at 64 Hz.
- No damage, smoke, flash or sound.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\grenades.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\grenades_physics.rs`

## 8. Out of scope

- Effects and damage (`9b`).
- Grenade inventory (`8d`).
- Network prediction (`13c-*`).
- Models or animations; changing `06` values.

## 9. Implementation plan

1. Read the collision API (ray/normal).
2. Implement the integration step with the exact pattern of `06` (half gravity, reflect, scale 0.45).
3. Add the rest threshold and the fixed array.

## 10. Acceptance criteria

- [ ] The grenade follows a parabola with half gravity.
- [ ] It bounces with 0.45 and comes to rest reasonably.
- [ ] It does not pass through walls or the floor.
- [ ] The array never exceeds 16 active; the oldest is recycled or the throw is rejected (documented).
- [ ] No allocations per tick.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; cross-platform hash of a trajectory (H-19); no-alloc.

## 12. Risks and findings

- Integration with a fixed `dt` must be stable; never use the frame delta.
- A bounce with almost-zero velocity can vibrate; apply a threshold.
- Effects are not implemented here; `9b` consumes them.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

