# 04_REFERENCIA_C99 — Rust patterns of the project

> **File name kept** from the C99 guide so that every link stays valid; the
> content is now the **Rust reference**. The reference code is ALWAYS the one
> in the repository (read it with the agent). This file collects conventions
> and typical mistakes. The legacy C conventions are summarised in §13 only to
> read `legacy-c/`.

---

## 1. GPLv3 header — every new `.rs` file

Copy the EXACT header of any existing file (e.g. `crates/openstrike-core/src/lib.rs`),
changing only the file name:

```rust
// Copyright (c) 2026 OpenStrike Project
// file_name.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// ... (full version in the existing files)
```

---

## 2. Conventions

```rust
// Types: PascalCase. Functions/variables: snake_case. Constants: SCREAMING_SNAKE_CASE.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 { pub x: f32, pub y: f32, pub z: f32 }

pub const SV_GRAVITY: f32 = 800.0;

// Mutate through &mut; small Copy types by value.
pub fn move_player(p: &mut Player, dx: f32) { p.pos.x += dx; }
```

- Every struct implements `Default` (zero) or has an explicit `new`; **there is
  no uninitialised memory in Rust**, so the C pitfall "struct left without
  `= {0}`" (finding F-21) cannot happen.
- Use the primitive types (`u8..u64`, `i8..i64`, `f32`) directly. `f64` is
  forbidden in the game loop. `usize` only for indexing.
- Public API of a module is small; helpers stay private.
- Module layout is in `03_CODIGO_MAP.md` (Part B).
- `rustfmt` default config; `clippy -D warnings`.

---

## 3. `unsafe` policy

| Place | Policy |
|---|---|
| `crates/openstrike-core` | `#![forbid(unsafe_code)]` — **no exceptions**. |
| `crates/openstrike/src/platform/gl.rs` | OpenGL calls (`gl::*` are `unsafe fn`). Wrap each in a small safe function. |
| `crates/openstrike/src/platform/{window,audio}.rs` | Only if an FFI call the `sdl2`/`rusty_enet` safe API cannot express is needed. |
| Everything else | `#![deny(unsafe_code)]` at crate level, `#[allow(unsafe_code)]` only on the authorised modules above. |

Rules for every `unsafe` block:

1. A `// SAFETY:` comment states the invariant that makes it sound.
2. It is as small as possible and wrapped by a safe function.
3. It is covered by a test or by the ASan job (`I-1`).
4. Never `transmute`, never `mem::zeroed()` on types with invariants, never
   `from_raw_parts` on data that came from the network.
5. Adding a new `unsafe` module requires a user decision.

---

## 4. Memory — game rules

```rust
// AT INIT (loading the map/assets) — heap allocation is allowed:
let map: Box<Map> = Box::new(Map::load("assets/maps/sala_prueba.json")?);

// IN THE GAME LOOP — NEVER allocate. Fixed, pre-sized buffers:
pub struct FixedVec<T: Copy + Default, const N: usize> { items: [T; N], len: usize }
static-size arrays:   let mut packet_buf = [0u8; 1024];
```

Forbidden inside `tick()`/`frame()` and everything they call:

`Vec::push` that may grow, `Vec::with_capacity` per call, `String`, `format!`,
`to_string`, `Box::new`, `Rc/Arc::new`, `HashMap/BTreeMap` inserts, `.collect()`
into heap containers, `clone()` of heap types, `println!` (it locks and may
allocate; use the counters/log feature).

Allowed: stack arrays, `FixedVec`, ring buffers, `slice` iteration, `copy_from_slice`.

**How it is enforced (task `M-3`, then `I-1`):** a test-only global allocator
(`CountingAlloc`) wraps `System`; tests run N ticks of the simulation and assert
`allocations_during_ticks == 0`. Any task that adds per-tick code must add its
function to that test. The count is the evidence; "I did not allocate" is not.

---

## 5. Errors and panics

- Fallible operations return `Result<T, E>` with a small own error enum
  (implement `Display`); no `unwrap()`/`expect()` outside tests and `main`
  start-up code.
- Array indexing from external data (network, files) must be bounds-checked
  explicitly (`get()`), never rely on a panic.
- `[profile.release] panic = "abort"`; a panic hook writes `crash.txt` next to
  the executable (release has no console on Windows — finding A.7).
- A failed optional subsystem (**audio**, fonts) downgrades to a no-op and logs
  a warning; it never aborts (`D-39`).
- Integer overflow: release builds wrap silently. In code where wrap is a bug
  use `checked_*`/`saturating_*`; where wrap is intended (tick counters), use
  `wrapping_*` explicitly and comment why (`u32` tick wrap).

---

## 6. Determinism (simulation in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`)

The host and the predicting client run the **same** `phys_tick`; results must
be bit-identical on Windows and Linux or reconciliation will constantly snap.

- `+ − × ÷`, `sqrt` are IEEE-exact in Rust on both targets. Good.
- **`f32::sin/cos/tan/atan2/powf/exp/ln` call the platform maths library and
  differ between targets.** In `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` every such call goes through
  `libm::sinf/cosf/atan2f/...` (pure-Rust, deterministic). Clippy rule
  (`disallowed_methods`) in `clippy.toml` bans the `std` versions in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`.
- Never use `f32::mul_add` unless the C version used FMA (it did not).
- No fast-math flags exist in Rust; do not enable `-C target-cpu=native`
  (the release must run on a 2010 CPU: baseline x86-64, SSE2 only; SSE4.2 is
  *not* assumed).
- Random numbers in the simulation: own deterministic PRNG (xorshift32)
  seeded as the task specifies (`tick_server ^ player_id` for recoil). Never
  `rand`/`getrandom` in the simulation. `getrandom` is allowed only for the
  session token (`D-19`).
- Iteration order of `HashMap` is random: do not use it in the simulation.
- Golden tests: traces recorded from the C build (`M-0`) must match the Rust
  output within `1e-3` per component for the whole trace (`M-6`).

---

## 7. Text and strings

```rust
// Fixed-capacity text in the loop:
pub struct FixedStr<const N: usize> { buf: [u8; N], len: usize }   // truncates, never allocates

// HUD numbers without heap: write! into a stack buffer implementing fmt::Write.
```

- Heap `String` only at load/UI-setup time.
- Map texture names and player names are `FixedStr<64>` / `FixedStr<24>`.
- Text from the network is validated as UTF-8 and length-limited before use.

---

## 8. Reading files

```rust
let bytes = std::fs::read(path)?;      // init-time only; the caller owns the Vec
```

Use paths relative to the working directory (the binary runs from the folder
that contains `assets/`). Normalise separators with `std::path::Path`. A
missing optional file (texture, WAV) is a warning with a fallback, never a
crash.

---

## 9. JSON and config

- Map files: `serde` + `serde_json` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (`D-35`) — **replaces the
  hand-written C parser**. Use `#[serde(default)]`, **do not** `deny_unknown_fields`
  (unknown keys must be ignored for forward compatibility), and check the hard
  limits after parsing (`MAP_MAX_*`): exceeding them is an `Err`.
- Settings (`11`) and stats (`18`): a tiny own `key=value` parser (no extra
  crates), returning defaults on any error.
- No other JSON/config crates without a decision.
- Fuzz target `fuzz_map_load` feeds arbitrary bytes to `Map::from_json_bytes`;
  it must never panic.

---

## 10. Network serialization (Systems 13/14)

> Concrete formats live in `06_REFERENCIA_GAME.md` (protected base) and in
> `multiplayer/04_SNAPSHOTS_PREDICCION.md` (header, composition and sizes).
> This document only fixes the Rust rules for serializing.

```rust
// Explicit, field-by-field, little-endian. NO #[repr(packed)] casts, NO transmute.
pub struct Writer<'a> { buf: &'a mut [u8], pos: usize }
impl Writer<'_> {
    pub fn u8(&mut self, v: u8) -> Result<(), WireError> { /* bounds-checked */ }
    pub fn u16(&mut self, v: u16) -> Result<(), WireError> { self.put(&v.to_le_bytes()) }
    pub fn f32(&mut self, v: f32) -> Result<(), WireError> { self.put(&v.to_le_bytes()) }
}
pub struct Reader<'a> { buf: &'a [u8], pos: usize }   // every read returns Err(Truncated) if short
```

Rules:

- Each wire struct has `const WIRE_SIZE: usize` and `const OFFSET_*` constants
  that mirror `multiplayer/04`; a unit test asserts
  `encode(decode(bytes)) == bytes` and `WIRE_SIZE == sum of fields`.
- Validate before using: length, packet type, `N` limits, `f32` finite
  (`is_finite()`), reserved flag bits, tick windows.
- Never index a received buffer directly; use `Reader`.
- Every field has a fixed width (`u8/u16/u32/i16/f32`), never `usize`/`isize`.
- Little-endian on the wire regardless of the host.
- Sizes are stated with their field-by-field composition; no approximate totals
  (`D-30`).
- The 1200 B limit is for the **real-time payload**, not a reassembled
  reliable message (`multiplayer/02_TRANSPORTE_ENET.md`).
- Fuzz targets `fuzz_decode_input`, `fuzz_decode_snapshot`, `fuzz_decode_event`
  exist for every decoder (created by the task that adds the decoder).

**Resolved (D-15):** the player state of `06` is **31 B serialized**; the
aligned in-memory struct is larger — the wire size is 31 B, never
`size_of::<T>()`.

---

## 11. Game loop (ported by `M-9` — do not redesign)

Accumulator pattern at 64 Hz: `frame_ms` clamped to 250 ms →
`while accumulator >= TICK_MS { update(1/64) }` → render with
`alpha = remaining fraction`. `TICK_RATE`/`TICK_MS` live in `main.rs`; if they
move, move the whole loop. Time source: `Instant` (monotonic); never the wall
clock.

---

## 12. Testing patterns

| Need | Pattern |
|---|---|
| Pure logic | Unit tests in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`, run on Linux and Windows CI |
| Parity with C | Golden traces in `tests/golden/*.json`, tolerance `1e-3` |
| No allocation in the tick | `CountingAlloc` test (§4) |
| Undefined behaviour in safe code paths | `cargo miri test -p openstrike-core` |
| Memory errors in `unsafe` glue | ASan job (`-Zsanitizer=address`, `I-1`) |
| Parsers | `cargo fuzz` targets + a seed corpus in `fuzz/corpus/` |
| Network | Headless loopback test (`13a-4`), no window, no SDL video |
| Windows 7 | Import-table gate + Wine smoke in CI; manual checklist `W7-1` |

Never disable a test (`#[ignore]`, `cfg`, commenting out an `assert!`) to make
CI pass: that is a task failure (`01_FLUJO_AGENTE.md` §3).

**Fuzz rule (added by `I-1`).** Every new decoder or parser adds its fuzz target
in its own task, with a seed corpus, through the script of the repository:

```bash
scripts/new_fuzz_target.sh fuzz_decode_<thing> "what it fuzzes"
```

It writes `fuzz/fuzz_targets/<name>.rs` (GPLv3 header, `fuzz_target!` skeleton),
the `[[bin]]` section of `fuzz/Cargo.toml` and `fuzz/corpus/<name>/`. The
scheduled `.github/workflows/fuzz.yml` discovers the file by itself and runs it
for ten minutes every week; the same task adds the 60 s run to the `fuzz-smoke`
job of `ci.yml`. **A decoder without a fuzz target is an incomplete task**, and
the gate is proven to fail on purpose (run `47653340715`).

---

## 13. Reading the legacy C (only for `legacy-c/`)

The old conventions (C99, `typedef` types, `static inline`, `malloc` only at
init, `strncpy/snprintf`, `__attribute__((packed))` structs, a hand-written
JSON parser) are described in `legacy-c/README.md` (written by `M-0`). The
common mistakes of that language — missing zero initialisation, `strcpy`,
unchecked `memcpy`, a `Map` on the stack, a forgotten `free` — are exactly the
classes of error the Rust migration removes. **Do not carry the C patterns into
Rust code.**

| C idiom | Rust replacement |
|---|---|
| `static Map g_map;` in BSS | `Box<Map>` created once at load |
| `malloc` + `free` at init | owned `Vec`/`Box`, dropped automatically |
| `strncpy` / `snprintf` | `FixedStr<N>` / `write!` into a stack buffer |
| `memcpy` from a packet | `Reader` with bounds checks |
| `__attribute__((packed))` | explicit `Writer`/`Reader` + `WIRE_SIZE` |
| `static` scratch (A\*) | caller-owned work struct |
| hand-written JSON parser | `serde_json` |
| `assert` / UB on bad input | `Result` + fuzzing |
