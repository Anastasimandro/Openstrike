# 12_TRAMPAS_CONOCIDAS — Mistakes that already happened, and the rule each one left

> Every entry below is a real event from a finished task (the ID is in parentheses; open that
> card's §12/§16 for the details). They are here because a model that has not seen them repeats
> them. Read **§0** in every session; read the section of your area before you write code.
> New findings are added by the session that makes them (`01_FLUJO_AGENTE.md`).
>
> Format: **what happened** → **rule**.

---

## 0. The twelve to know by heart

1. A test can pass for the wrong reason → **disable your fix once and see the test fail** (`HULL-1`).
2. The first implementation is often wrong; CI finds it → **push early, read the red job, fix only that** (`M-6d`, `6b`, `7b`).
3. `clippy -D warnings` is part of "done" → **fix the code, do not `#[allow]` it** unless you write why (`M-9`, `6b`, `7a-2`).
4. `Cargo.lock` is committed (D-51) → **change it only for a dependency of the task or for the version bump** (`cargo update --workspace`, never a plain `cargo update`); CI runs `--locked` and fails if it is stale.
5. Golden data is the oracle → **if it fails, your code is wrong** (`M-5`, `HULL-1`).
6. Frozen C and assets are not yours → **report defects, do not fix them** (`M-6b`, `M-8`).
7. The tick allocates nothing → **no `Vec::push`, `Box::new`, `String`, `format!`** and check with `no_alloc` (`M-3`, `7b`).
8. Floats are compared bit-exactly in parity code → **no `mul_add`/FMA, no new epsilon** (`M-5`).
9. Linux-only code (`gl-smoke`, ASan) is invisible to your Windows build → **read the Linux log** (`7b`).
10. The card text can be stale → **the code wins; write the difference down** (`M-6d`, `M-6b`).
11. Never overwrite a file with a command that also reads it (`HULL-1`).
12. Say "not verified" instead of guessing (`HULL-1`, `6b`).

---

## 1. Build, CI and process

- **`git push` did not start CI.** On this account a push does not always trigger `ci.yml`.
  → `gh workflow run ci.yml -R Anastasimandro/Openstrike --ref <your branch>` (`AGENTS.md` §6).
- **The newest run may not be yours.** Right after a push, or when it started no run, the top of
  `gh run list` is an older commit. → Always filter with `--commit "$(git rev-parse HEAD)"`.
- **No local linker/toolchain.** The user's machine has no MSVC/MinGW and often no `cargo`; `6b` and
  `M-6d` compiled nothing locally. → Never write "tests pass" without a CI run id or a local run you
  actually saw. Write "CI not observed" if that is the truth.
- **The `fmt` job cannot fail.** It runs `cargo fmt --all` before `--check`, so it reformats instead
  of verifying; and the pinned nightly rewrites nine files outside any task (`M-6b`, `M-6d`).
  → Keep only your files' hunks; do not commit the rest.
- **`gl-smoke` and ASan are Linux-only.** The test file is `cfg(target_os = "linux")`: a warning like
  `unused_mut` appears only there (`7b`), and a forgotten `end_2d` made it count 20 draw calls instead
  of 21 (`7a-2`). → After a green Windows build, still read the `GL smoke` and `ASan` jobs.
- **CRLF breaks shell scripts.** A checkout with CRLF turns `#!/usr/bin/env bash\r` into an error
  (`I-2`). → `.sh` files stay LF (`*.sh text eol=lf`).
- **Heavy fixtures time out under Miri.** The 65k-vertex map and the 50,000-triangle case run for tens
  of minutes interpreted (`M-4`, `M-5`). → Gate them with `#[cfg(not(miri))]` or reduce counts under
  `cfg(miri)`; keep the equivalence checks running.
- **`golden/` is gitignored.** When `M-4` and `M-5` ran, the `golden-check` job uploaded no artifact, so
  they derived the traces with a float32-faithful reimplementation (`Math.fround`); since `M-6` the job
  uploads the `golden-traces` artifact. → The committed fixtures live in
  `crates/openstrike-core/tests/data/`; do not look for `golden/` in the repo.
- **A dump file is not valid JSON.** `golden_dump.c` writes a stray `,` in `map_sala_prueba.json`
  (`M-6b`). → Frozen C stays frozen; handle it in the reader of the test and record a finding.
- **Findings numbers collide.** `03_CODIGO_MAP.md` uses `F-31` and `F-32` twice for unrelated items
  (`M-6d`). → Identify a finding by its title, not only by its number.

## 2. Clippy, formatting and style

- `clippy.toml` disallows `Box::new` in the loop (`M-9`), `Vec::push` (tests included, `HULL-2` dry
  run) and `f32::sqrt` (use `openstrike_core::math::sqrt`, `HULL-1`). → Collect with iterators
  (`(0..n).map(..).collect()`), allocate at start-up behind a scoped `#[allow]` with the reason.
- **`suboptimal_flops` / `mul_add` must NOT be applied** in parity code: FMA rounds differently from
  the frozen C and breaks bit parity (`M-5`). The modules carry a documented `allow`.
- Lints that already fired on new code: `doc_link_code`, `missing_const_for_fn`,
  `needless_range_loop`, `similar_names`, `unused_mut`, `trivially_copy_pass_by_ref`, `while_float`,
  `uninformed_format_args`, an 8-argument function, `struct_excessive_bools`, `missing_docs` on a
  new `pub fn`, `option_if_let_else` (an `if let … else` on an `Option`; write an early `return`).
  → Run clippy on **all targets** (`--all-targets`) and fix the code. A public function needs `///`.
- A warning list that predates you exists (`manual_range_contains` in `ray_triangle`, two errors with
  stable clippy). → Do not "fix" lines outside your scope to silence them.

## 3. Tests

- **A test that cannot fail.** The first fast-fall test in `HULL-1` was saved by another feature, so
  removing the fix did not fail it; a control walked off the far edge of a box. → Mutation check:
  disable the thing under test, the test must fail; assert on peaks/extremes, not on the end state.
- **Never loosen the oracle.** Parity cases can sit exactly on a boundary (`t = 16 = PLAYER_RADIUS`,
  `t >= RADIUS` decides, `M-5`). → Do not add an epsilon to make a case pass.
- **Non-finite inputs.** `distance_value(f32::INFINITY)` returned 0 because the finiteness guard ran
  first, so an infinitely far sound would have played at full volume (`6b`). → Test `INFINITY`, `NaN`,
  0 and negative values of every public numeric function.
- **Host and client ticks are different clocks.** The loopback test joined at host tick 0, so it
  passed while every late joiner had its events dropped as out of the window. → In network tests,
  run the host for a while **before** the client connects.
- **Resources opened and never closed in a test.** A batch was opened but `end_2d` was never called,
  so nothing flushed (`7a-2`). → Every `begin_*` in a test has its `end_*`.
- **Measuring allocates.** Asking the font to measure an *empty* line allocates once per frame;
  60 frames = 60 allocations (`7b`). → The allocation counter (`counting_alloc`) is part of the test;
  skip work that has nothing to draw.
- **A test that depends on a moved fixture.** `M-6b` moved the 32 u box; a card still named the old
  spawn point (`M-6d`). → Take coordinates from the real asset (`assets/maps/sala_prueba.json`), not
  from the card.
- **Test room quirks.** The JSON repeats the key `light` in one face (`M-4`): the loader keeps the first
  value. The committed `assets/sounds/test.wav` is not a WAV (`F-36`): the audio test generates its
  own fixture.
- **Windows-only silence.** Tests that exist only for Linux (`gl-smoke`) are never run by your local
  Windows build. → Say which tests you could not run.

## 4. Determinism, memory and performance

- **Stack overflow in a thread.** A `Map` on the stack crashed with `SIGSEGV` in `___chkstk_ms`
  (`M-9b`); the tables are built as boxed slices (`vec![..].into_boxed_slice()` +
  `Box<[T; N]>::try_from`) so no multi-MB temporary touches the stack (`M-4`). → Large structures live
  on the heap, created at load time.
- **Trigonometry.** `f32::sin/cos` differ between targets. → Simulation maths go through `libm`
  (`04_REFERENCIA_C99.md` §6).
- **The C code is stricter than it looks and sometimes wrong.** The C loader skipped extra items
  silently; Rust returns `Err` (`M-4`). The C tick falls the moment the axis leaves an edge and lets a
  jump through a ceiling (`HULL-1`). → Port behaviour exactly *unless a decision says otherwise*;
  record differences, switch them with a flag, never edit the traces.
- **Query caps drop data silently.** `block_walls` keeps 1,024 candidates; a triangle beyond that is
  lost (`M-5`). → A cap needs a visible signal (counter or finding) — see `HULL-2`.
- **Performance claims need measurements.** The only measured number is `H-13`
  (`08_HIPOTESIS_PRUEBAS.md`). → Never write "faster/slower" without one.

## 5. Physics specifics (read before touching `physics/**`)

- **The tick is frozen.** `pmove.rs` ports the C tick; 14 traces and a hash pin it. New behaviour is a
  second pass that only acts where the C tick was wrong, or sits behind `PhysPlayer::hull_pass`
  (`D-50`). The golden and hash tests set `hull_pass = false`.
- **A push needs a side.** A wall push without a "the axis is in front of the face" test pushes a player
  that stands *over* a box into it (`HULL-1`, `bhop_chain_8` tick 237). A resolution probe that reaches
  the far face of a thin brush pushes a spawn through it (`M-6d`).
- **Ramps are not floors for new rules.** Ledge support on any floor changed a ramp trace (`HULL-1`,
  tick 425); only flat floors (`normal.y ≥ 0.95`) count.
- **`SV_STEPSIZE` is 18** (`D-47`). The 32 u box is a wall for walking players. Do not "fix" it.
- **Step-up still moves 20 u in one tick** (as C); its clearance check exists, a smooth step does not.
  That is a feel decision for the user.

## 6. Rendering, text and assets

- **GL 2.1 / GLSL 1.20 only**; 150 draw calls and 512×512 textures are limits, not goals. The HUD
  frame costs about ten draw calls (`gl_smoke` bounds it).
- **The font allocates per uncached query** (`7a-1`, `7b`). Cache text lines; do not call the measure
  function per frame for text that did not change.
- **Missing textures draw a checkerboard** instead of failing (`M-7`): keep that fallback.
- **Audio is optional** (`M-8`): no device or no file must never abort the game; and the program must
  not rely on `assets/sounds/**` containing a usable WAV.

## 7. Documentation and scope

- **Scope conflicts are findings, not licences.** `M-8` could not add `--audio-selftest` because
  `main.rs` was not in §7; it implemented the rest and reported the conflict.
- **A card can be wrong about the world.** `M-6b` found the waypoint graph is complete, not
  "neighbours only". → Verify claims in §3 against the asset before you design around them.
- **Statuses drift.** Several cards kept "⬜ pending" after their task was ✅. → Update the card's
  status line *and* the board row when you finish.
- **Counts drift.** The board said 79 tasks while 83 were listed (`3.10.0` recounted it). → When you
  add a task, change the arithmetic in `02_TAREAS.md` §1 and `00_ORDEN_IMPLEMENTACION.md` §3.
- **Versions.** An implementation task bumps the repo PATCH, `CHANGELOG.md`, `Cargo.toml`, and sets
  `GUIDE_VERSION`; a docs-only session bumps the guide version only (`10_VERSIONES.md` §4). Run
  `bash scripts/check_version.sh` before you push.
