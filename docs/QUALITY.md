# QUALITY — the Rust gates of OpenStrike

> Created by task `I-1`. Every gate below runs in GitHub Actions, which is the
> only build authority of the project (`01_FLUJO_AGENTE.md` §6). A local
> toolchain is optional: each gate lists the command that reproduces it when
> one exists.

---

## 1. What each gate catches

| Gate | CI job | Catches | Where |
|---|---|---|---|
| `fmt` | `fmt` | formatting drift | `ci.yml` |
| `clippy` | `clippy` | lints, `-D warnings` | `ci.yml` |
| unit and integration tests | `test-linux`, `test-windows` | logic and parity regressions | `ci.yml` |
| Miri | `miri` | undefined behaviour in the **safe** core | `ci.yml` |
| cargo-deny | `deny` | licences not compatible with GPLv3 | `ci.yml` |
| **ASan** | `asan` | memory errors in the **`unsafe` glue** | `ci.yml` |
| **no allocation** | `no-alloc` | heap use in the tick and the collision queries | `ci.yml` |
| fuzz smoke | `fuzz-smoke` | a panic on malformed input, 60 s per push | `ci.yml` |
| **fuzz, long** | `fuzz` | the same, 10 minutes per target, weekly | `fuzz.yml` |
| GL smoke | `gl-smoke` | the renderer, draw calls and GL leaks under Mesa | `ci.yml` |
| Windows 7 import gate | `win7-build` | APIs that Windows 7 SP1 does not have | `ci.yml` |
| Wine smoke | `wine-smoke` | the packaged binary starts and loops headless | `ci.yml` |
| version check | `version-check` | `VERSION`, `CHANGELOG.md`, `GUIDE_VERSION` drift | `ci.yml` |

The bold rows are the ones `I-1` added or made required.

---

## 2. ASan on the unsafe glue (`asan`)

The core crate forbids `unsafe` (`04_REFERENCIA_C99.md` §3), so the sanitizer
has nothing to find there. The application crate is different: `platform/gl.rs`
wraps every OpenGL entry point and hands the driver pointers to buffers,
strings and out-parameters.

The job:

1. installs the pinned nightly with `rust-src`;
2. rebuilds the standard library with the sanitizer
   (`RUSTFLAGS=-Zsanitizer=address`, `-Zbuild-std`) — a plain dependency build
   would instrument only half of the process;
3. runs `cargo test -p openstrike --features gl-smoke` under `xvfb-run` with
   Mesa software GL, so `tests/gl_asan.rs` (vertex buffer, texture, shader
   info logs, draw, framebuffer readback) and `tests/gl_smoke.rs` execute;
4. fails on any report: `ASAN_OPTIONS=detect_leaks=1:halt_on_error=1`.

Reproduce locally (Linux, a toolchain, the SDL2/GL development packages):

```bash
RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=1:halt_on_error=1 \
LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a \
  cargo test -p openstrike --target x86_64-unknown-linux-gnu \
    -Zbuild-std --features gl-smoke
```

**Suppressions.** Leak detection would otherwise report the process-lifetime
caches of the driver and of X11, which are not project defects. The job writes
`$RUNNER_TEMP/lsan.supp` and every entry names a **system library**
(`libGL`, `libgallium`, `libLLVM`, `libdrm`, `libX11`, `libxcb`,
`libxshmfence`, `libSDL2`, `libasound`, `libdbus`, `libpulse`). A suppression
that names OpenStrike code is a defect of this document, not a fix. The file
lives in the job, not in the repository, so it cannot silently grow.

`detect_odr_violation=0` is off on purpose: the C runtime linked through SDL2
defines symbols the Rust runtime also provides, and ODR reports there are noise.

---

## 3. Miri on the safe core (`miri`)

The `miri` job is a matrix with one job per test binary: the unit tests of
`src/` (`--lib`) and each integration test file of
`crates/openstrike-core/tests/` (`--test <name>`). Miri is single-threaded and
very slow, so running all binaries in one job took about 50 minutes; the matrix
runs the same tests in parallel and the slowest binary sets the wall time. The
long randomised sweeps are compiled down under `cfg(miri)` in the tests
themselves (`tests/collision.rs`: 10,000 queries become 8, 1,000 boxes become
4, 36 waypoint edges become 4). The checks are the same; only the number of
cases changes. The matrix job is part of the `summary` gate, so it is required.

Reproduce locally:

```bash
cargo miri setup
cargo miri test -p openstrike-core --lib
cargo miri test -p openstrike-core --test collision
```

---

## 4. The allocation gate (`no-alloc`)

`crates/openstrike-core/tests/no_alloc.rs` installs a counting global allocator
and asserts that the measured closures allocate **zero** bytes: the maths, the
fixed containers, the zone queries, A\*, the six collision queries, the
penetration resolution and 10,000 ticks of the real simulation.

The job runs it in **release** mode (`cargo test -p openstrike-core --release
--test no_alloc`) because that is the profile the game ships; a debug-only pass
would prove nothing about the build the player runs. It is part of the
`summary` gate, so it is required.

Any task that adds per-tick code extends the measured closures: the count is
the evidence, "it does not allocate" is not (`04_REFERENCIA_C99.md` §4).

Reproduce locally:

```bash
cargo test -p openstrike-core --release --test no_alloc
```

---

## 5. Fuzzing (`fuzz-smoke`, `fuzz`)

| Workflow | Trigger | Duration | Output |
|---|---|---|---|
| `.github/workflows/ci.yml` → `fuzz-smoke` | every push and pull request | 60 s | job failure on a crash |
| `.github/workflows/fuzz.yml` → `fuzz` | Mondays 03:00 UTC, `workflow_dispatch` | 600 s per target | `fuzz-crash-<target>` artifact with the input |

`fuzz.yml` lists `fuzz/fuzz_targets/*.rs` in a first job and feeds the result to
the matrix, so a new target is picked up by the long runs without editing the
workflow.

**Rule (`04_REFERENCIA_C99.md` §12).** Every new decoder or parser adds its
target in its own task, with a seed corpus:

```bash
scripts/new_fuzz_target.sh fuzz_decode_snapshot "the snapshot decoder"
```

The script writes the target with the GPLv3 header, adds the `[[bin]]` section
to `fuzz/Cargo.toml`, creates `fuzz/corpus/<target>/` and prints the remaining
manual steps (call the decoder, add seeds, add the 60 s smoke run to `ci.yml`).

Reproduce locally:

```bash
cargo install cargo-fuzz --locked
cargo fuzz run fuzz_map_load -- -max_total_time=60
```

---

## 6. Why the core is not under ASan

ASan needs instrumented code to observe an out-of-bounds access. The core has
no `unsafe` (`#![forbid(unsafe_code)]`) and every index into an array built from
external data is bounds-checked (`get()`, `Reader`), so a memory error there is
a compile error, not a test result. Miri, the `no_alloc` gate and the fuzz
targets cover that crate instead; ASan covers the glue that the type system
cannot.

---

## 7. Order of a failing session

1. Read the whole job log, not only the last error.
2. Reproduce with the command of that gate when a toolchain exists; otherwise
   fix from the log and push once.
3. Never disable, ignore or weaken a gate to make CI pass
   (`01_FLUJO_AGENTE.md` §3). A gate that is wrong is a task of its own.
