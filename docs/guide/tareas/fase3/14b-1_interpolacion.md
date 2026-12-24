# 14b-1 — Remote interpolation

## 1. Identification

- ID: `14b-1` · Phase 3 · Status: ✅ done (repo `0.0.65`, 2026-12-24)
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

## 16. Result

```text
RESULT  14b-1 — done
COMMITS 4767074  ·  CI 51622272219: green (all jobs, including Miri interpolate,
        Tests Linux/Windows, Windows 7 Build + import gate, Wine smoke, no-alloc)
FILES   crates/openstrike-core/src/net/interpolate.rs (new)
        crates/openstrike-core/tests/interpolate.rs (new)
        crates/openstrike-core/src/net/mod.rs (module + re-exports; outside §7)
        .github/workflows/ci.yml (interpolate in Miri matrix; outside §7)
        VERSION, GUIDE_VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md,
        docs/guide/** (bookkeeping + guide copy)
TESTS   local pinned nightly-2026-10-14, target x86_64-pc-windows-gnu:
        cargo test -p openstrike-core --locked --test interpolate -> 10 passed
        cargo test -p openstrike-core --locked -> all suites green
        cargo clippy -p openstrike-core --all-targets --locked -- -D warnings -> clean
        rustfmt --edition 2021 --check on the two new files -> clean
        CI: pending (Linux/Windows tests, Miri interpolate, win7-build, no_alloc)
CRITERIA
[x] 1. The interpolated position is continuous between snapshots.
    evidence: position_interpolates_linearly_and_continuously (100 linear
    steps with equal deltas), tick_wrap_interpolation_is_continuous_property
    (64 Hz quarter-tick steps across u32 wrap), twenty_hz_snapshots_render_
    smoothly_at_64_hz (every 64 Hz frame advances)
[x] 2. Angles rotate along the shortest path (including across ±180°).
    evidence: angles_follow_the_shortest_path (170↔-170 through ±180 and
    10↔350 through 0, endpoints, clamps, non-finite) and
    angle_property_shortest_arc_and_seam (grid of angles/fractions)
[x] 3. Without a next snapshot nothing is extrapolated.
    evidence: missing_next_snapshot_never_extrapolates (one snapshot, before
    oldest, on newest, past newest and far after all keep the stored pose)
[x] 4. With 20 Hz snapshots the movement looks smooth.
    evidence: twenty_hz_snapshots_render_smoothly_at_64_hz (snapshots on the
    64 Hz grid 0,3,6,9,12,16...; every frame after warmup moves 0.4..1.6 ticks,
    max step <= 1.5, pose within 0.5 tick of ideal render time; the one-frame
    0.4-tick clamp at arrival is the 3-snapshot window boundary, no
    extrapolation)
[x] 5. No per-frame allocations.
    evidence: interpolation_operations_do_not_allocate (1,000 cycles at 0
    allocations; Miri cut to 8)
[x] 6. Common Rust gates.
    evidence: local clippy/rustfmt/tests green; CI run 51622272219 green in all
    jobs (Format, Lint, Tests Linux/Windows, Windows 7 Build and import gate,
    Wine smoke, Miri interpolate, no-alloc release); core keeps
    #![forbid(unsafe_code)]; no_alloc 7 passed locally; remote 6 passed
FINDINGS
1. `pub mod interpolate;` + re-exports in core/src/net/mod.rs and the
   `interpolate` entry in the Miri matrix of ci.yml are bookkeeping outside §7
   (same pattern as 14a/13d-2).
2. The render clock advances with injected milliseconds (`latest_tick +
   elapsed - delay`), consistent with multiplayer/04 §8; it never reads the
   local alpha. `interpolate_at` returns oldest pose before the window and
   newest pose after it (no extrapolation).
3. With the 3-snapshot ring of 14a and the discrete 64 Hz snapshot grid (some
   20 Hz snapshot spans are 93.75 ms < 100 ms delay), the oldest retained
   snapshot can be 0.4 tick after the render tick for one frame at arrival;
   interpolation clamps to it instead of extrapolating.
4. Renderer/client-loop wiring to this module is outside §7 (files not listed);
   `ClientMatch` keeps latest pose only and `Renderer::draw_frame(alpha)` is
   untouched. Local Miri on the Windows GNU target aborts after all tests pass
   inside the Windows std allocator dealloc (Stacked Borrows in
   `std::sys::alloc::windows`); the Linux CI Miri job is the evidence.
NOT VERIFIED Renderer wiring and real 2-PC visual validation (out of scope);
             local Miri on the Windows GNU target hits the Windows std
             allocator dealloc issue noted in Findings 4 (CI Linux Miri green).
VERSIONS: guide 3.10.37 · repo 0.0.65+4767074 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.65_2026-12-24_run-51622272219
NEXT     14b-2 (MD2 models, needs 14b-1 ✅); do NOT start it
```

