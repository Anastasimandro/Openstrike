# 05_REFERENCIA_LIBS — Toolchain · SDL2 · OpenGL 2.1 · crates · SDL2_mixer · ENet · CI

> REAL reference code: `crates/openstrike/src/main.rs` (SDL2),
> `crates/openstrike/src/platform/gl.rs` (GL),
> `crates/openstrike/src/renderer/` (VBO/shaders/textures). Until `M-7`/`M-9`
> exist, the reference is the legacy C in `legacy-c/` (`main.c`, `gl.c`,
> `renderer.c`, `textures.c`).
>
> Version numbers below are the **audited candidates**. The task `M-1`
> commits the real `Cargo.lock`; the task `M-2` proves each dependency imports
> only Windows 7 APIs. **A version in this file that disagrees with
> `Cargo.lock` is wrong — fix the file.**
>
> Legend: ✅ in use in the legacy C · 🔜 pending in Rust.

---

## 1. Toolchain and targets 🔜 (`M-1`, `M-2`)

| Item | Decision |
|---|---|
| Compiler | Rust **nightly, pinned by date** in `rust-toolchain.toml` (**confirmed `nightly-2026-10-14`** by `M-2` spike, decision `D-46`) |
| Components | `rust-src` (needed by `-Zbuild-std`), `clippy`, `rustfmt`, `miri` |
| Windows target (release) | `x86_64-win7-windows-gnu` — **Tier 3**: no precompiled `std`; built with `-Zbuild-std=std,panic_abort` |
| Linux target | `x86_64-unknown-linux-gnu` |
| Edition | 2021 |
| Cross-compiling | On Linux CI with `mingw-w64` (`x86_64-w64-mingw32-gcc` as linker). No local toolchain on the user's PC |
| Dependency lock | `Cargo.lock` committed; CI uses `--locked` / `--frozen` |
| Upgrading the nightly | A **task**, never "on the way": bump the date, run the whole pipeline + `W7-1` |

Why nightly + Tier 3: Windows 7 is below the Tier 1/2 Windows baseline of
current Rust, so the only supported way to produce a Windows 7 binary with a
modern compiler is the `*-win7-windows-*` targets, which have no precompiled
standard library. A newer nightly can break them (this happened with
`is_console` missing in `std` for the win7 targets in October 2026), which is
why the date is **pinned** and bumped deliberately.

Minimal files (created by `M-1`):

```toml
# rust-toolchain.toml
[toolchain]
channel = "nightly-2026-10-14"      # Confirmed by M-2 (D-46)
components = ["rust-src", "clippy", "rustfmt", "miri"]
targets = ["x86_64-unknown-linux-gnu"]
profile = "minimal"
```

```toml
# .cargo/config.toml
[alias]
win7 = "build -Zbuild-std=std,panic_abort --target x86_64-win7-windows-gnu --release --locked"

[target.x86_64-win7-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
rustflags = ["-L", "deps/windows/SDL2/x86_64-w64-mingw32/lib",
             "-L", "deps/windows/SDL2_mixer/x86_64-w64-mingw32/lib",
             "-L", "deps/windows/SDL2_ttf/x86_64-w64-mingw32/lib"]   # verified by M-2

[profile.release]
panic = "abort"
lto = "thin"
codegen-units = 1
opt-level = 3
```

> Do **not** set `-C target-cpu=native`: the build must run on a 2010 CPU.

### Windows 7 verification (CI + manual)

CI cannot run a real Windows 7. It gates the two things it can:

1. **Import-table gate** (`M-2`): after the build, list the imported symbols of
   `openstrike.exe` and every shipped DLL with `x86_64-w64-mingw32-objdump -p`
   and **fail** if any import is in the denylist of Windows 8/10-only APIs:

   `ProcessPrng` (bcryptprimitives), `GetSystemTimePreciseAsFileTime`,
   `WaitOnAddress`, `WakeByAddressSingle`, `WakeByAddressAll`,
   `SetThreadDescription`, `CreateFile2`, `GetOverlappedResultEx`,
   and any import from `combase.dll` / `api-ms-win-*` forwarders not present on
   Windows 7.

   The list is **initial**; whoever finds another offending API extends the
   script (`scripts/check_win7_imports.sh`) in the same commit.
2. **Wine smoke** (`M-2`): the headless tests of the Windows build run under
   Wine. Wine is **not** Windows 7: passing proves the binary starts, not that
   it works on Win7.

The real proof is the manual checklist `W7-1` on a Windows 7 SP1 machine/VM.

---

## 2. Crates 🔜 (the only dependency list; adding one needs a decision)

| Crate | Where | Purpose | Notes |
|---|---|---|---|
| `sdl2` 0.38.x | app | window, input, GL context, mixer, ttf (features `mixer`, `ttf`) | links SDL2 dynamically; DLLs shipped |
| `gl` 0.14.x | app | generated OpenGL bindings (GL 2.1 + extensions) | replaces the hand-written loader |
| `image` 0.25.x, `default-features = false, features = ["png"]` | app | PNG decoding | **pure Rust**; replaces `stb_image` (`D-35`) |
| `serde` + `serde_json` 1.x | core | map JSON | replaces the hand-written parser |
| `libm` 0.2.x | core | deterministic trig for the simulation | see `04` §6 |
| `rusty_enet` 0.4.x | net (`openstrike-net`) | ENet 1.3.18 transport | transpiled from ENet 1.3.18 with a safe API; the core crate keeps only the protocol types |
| `getrandom` 0.2.x | app | 128-bit session token (`D-19`) | 0.2 uses `RtlGenRandom`, fine on Windows 7 |

Dev-only: `cargo-deny`, `cargo-fuzz` (+ `libfuzzer-sys`), `miri`.

Rules:

- No async runtime, no ECS framework, no windowing crate other than SDL2.
- **Every new crate** must pass the import-table gate and `cargo deny`
  (licence compatible with GPLv3; no advisories). Pure-Rust crates that call
  Windows APIs (`windows-sys`, `windows-core`) are the usual source of
  Windows 8+ imports: check them first.
- Feature flags are minimal and listed in `Cargo.toml` with a comment.

---

## 3. ✅ SDL2 — window and input (reference: `main.rs`; legacy `main.c`)

```rust
// init — GL attributes BEFORE creating the window
let sdl = sdl2::init()?;
let video = sdl.video()?;
let gl_attr = video.gl_attr();
gl_attr.set_context_version(2, 1);
gl_attr.set_double_buffer(true);
gl_attr.set_depth_size(24);
let window = video.window("OpenStrike", 1280, 720).opengl().position_centered().build()?;
let _ctx = window.gl_create_context()?;
gl::load_with(|s| video.gl_get_proc_address(s) as *const _);   // AFTER the context exists
video.gl_set_swap_interval(1)?;                                  // VSync
```

```rust
// FPS mouse
sdl.mouse().set_relative_mouse_mode(true);
// MouseMotion { xrel, yrel } → accumulate per tick

// Keyboard — polling (better than events for movement)
let kb = event_pump.keyboard_state();
let w = kb.is_scancode_pressed(Scancode::W);   // SPACE, LCtrl, LShift likewise
// Close: drop order of context → window → sdl handles shutdown.
```

Linux build needs the SDL2 development packages (`libsdl2-dev`,
`libsdl2-mixer-dev`, `libsdl2-ttf-dev`, `libgl-dev`); Windows uses the vendored
MinGW libraries in `deps/windows/**` (DO NOT TOUCH) plus the pinned downloads
of §7.

---

## 4. ✅ OpenGL 2.1 (reference: `platform/gl.rs` + `renderer/mod.rs`)

- Load every function with `gl::load_with` + `SDL_GL_GetProcAddress` (on
  Windows `opengl32.dll` does not export GL > 1.1). The `gl` crate makes this a
  single call; there is no hand-maintained pointer list any more.
- **NEVER use VAOs** (GL 3.0+; the `gl` crate exposes them — do not call
  `GenVertexArrays`). Correct per-frame pattern: bind VBO →
  `VertexAttribPointer` with `offset_of!` → enable → `DrawArrays` → disable →
  unbind.
- Static VBO: `BufferData(ARRAY_BUFFER, n*32, ptr, STATIC_DRAW)` only when the
  map is (re)loaded. `MapVertex` is `#[repr(C)]` (32 bytes) with a compile-time
  assert on `size_of` and `offset_of!`.
- Textures ≤ 512×512, `GL_NEAREST` (no bilinear — faster on the 310M), wrap
  `REPEAT`.
- Shaders: compile with the info log going to the log (pattern
  `compile_shader`/`create_program`). GLSL 1.20: `attribute/varying`,
  `texture2D`, `gl_FragColor`. No `#version 330`.
- All GL calls are `unsafe`; they live only in `platform/gl.rs` behind safe
  functions with `// SAFETY:` comments (`04` §3).

## 5. ✅ Images — PNG with the `image` crate (replaces `stb_image`)

```rust
let img = image::open(path)?            // only the "png" feature is enabled
    .flipv()                            // GL origin is bottom-left
    .into_rgba8();
let (w, h) = img.dimensions();
if w > 512 || h > 512 { /* WARN: exceeds the 310M limit → use the fallback */ }
// upload with TexImage2D RGBA, then DROP the buffer (it is freed automatically)
```

Only PNG is supported (the previous C build accepted PNG/TGA/BMP/JPG; the
shipped assets are PNG — `D-35`).

---

## 6. 🔜 SDL2_mixer — System 6 (`M-8`, `6a`, `6b`)

```rust
// after sdl2::init(); audio is OPTIONAL (D-39): every failure downgrades to "no audio"
let audio = match sdl.audio() { Ok(a) => Some(a), Err(e) => { log::warn!("audio: {e}"); None } };
if audio.is_some() {
    if let Err(e) = sdl2::mixer::open_audio(44100, sdl2::mixer::DEFAULT_FORMAT, 2, 2048) {
        /* warn and keep going with audio = disabled */
    }
    sdl2::mixer::allocate_channels(32);      // 32 simultaneous channels (project rule)
}
let chunk = sdl2::mixer::Chunk::from_file("assets/sounds/ak47_fire.wav");   // Err → warn, skip
// Channel::all().play(&chunk, 0)   // first free channel
```

### Positional sound — `Mix_SetPosition`
```text
angle 0–360 (0 = front, 90 = right, 180 = behind) · distance 0–255 (255 = silence)
CAUTION: the C function returns 0 on ERROR (opposite to the rest of SDL).
```
```rust
let ang = libm::atan2f(rel_x, rel_z).to_degrees();          // normalise to 0..360
let dist = (libm::sqrtf(rel_x * rel_x + rel_z * rel_z) / 1500.0).min(1.0);   // MAX_DIST 1500
channel.set_position(ang as i16, (dist * 255.0) as u8)?;
```
**Project rule:** positioning only on active sounds; 32 channels maximum;
per-entity management with a fixed array `channel_entity[32]`.

### Shipping SDL2_mixer
SDL2_mixer 2.8.0 for MinGW needs `libxmp.dll` next to it. Both come from
**pinned URLs with SHA-256** (§7) and are copied beside the exe by the CI
packaging step. Linux uses `libsdl2-mixer-dev`.

---

## 7. CI downloads — pinned or vendored (`D-43`)

Every external binary used by the pipeline is either committed (vendored) or
downloaded from a fixed URL and verified:

```bash
curl -fsSL "$URL" -o file.zip
echo "$SHA256  file.zip" | sha256sum -c -        # fail the job on mismatch
```

The URLs and hashes live in **one** file, `ci/pins.env`, read by every job. A
download without a hash, or from `master`/`latest`, fails review. (The legacy CI
re-downloaded `stb_image.h` from `master` over the vendored copy and fetched
SDL2_mixer/`libxmp` unpinned — finding F-27.)

---

## 8. ✅ ENet 1.3.18 — Systems 13/14 (`13a-1`)

> Full specification: `multiplayer/02_TRANSPORTE_ENET.md`. Do not build ACKs,
> windows or a parallel transport: ENet already provides them.

The Rust project uses **`rusty_enet`**, a port of ENet 1.3.18 with a safe API
(wire-compatible with the C library).

> **Implemented in `13a-1` (repo `0.0.50`):** pinned `rusty_enet = "=0.4.0"`
> (MIT; ENet 1.3.18, `Version::current()` = 1.3.18), used only by
> `crates/openstrike-net/src/transport.rs`. Exact 0.4.0 signatures: `Host::new(socket: S,
> settings: HostSettings) -> Result<Host<S>, HostNewError<S>>` with `HostNewError` in
> `rusty_enet::error`; `Host::service(&mut self) -> Result<Option<Event<S>>, S::Error>`
> (one event per call, non-blocking, `None` when no event); `Host::flush(&mut self)`;
> `Host::connect(&mut self, address: S::Address, channel_count: usize, data: u32) ->
> Result<&mut Peer<S>, NoAvailablePeers>`; `HostSettings` has `peer_limit`,
> `channel_limit`, `incoming_bandwidth_limit`, `outgoing_bandwidth_limit` (both
> `Option<u32>`, `None` = no limit), `compressor`, `checksum`, `time`, `seed` and
> `Default`. `impl Socket for std::net::UdpSocket` sets non-blocking and broadcast in
> `init`. `Host<S>` implements `Drop` (`enet_host_destroy`). On Windows/Linux the crate
> is pure Rust over `std::net::UdpSocket` (`ws2_32` only); `js-sys` is a `wasm32`-only
> dependency.

Conceptual use (the exact signatures of the pinned version are above):

```rust
// HOST: server + simultaneous client.
// peer_count = 10 → 9 remote + 1 transient reconnection slot.
// channel_limit = 2 → channel 0 reliable, channel 1 unreliable sequenced.
let host = Host::new(socket_bound_to_27015, HostSettings { peer_limit: 10, channel_limit: 2, .. })?;

// CLIENT
let peer = host.connect(server_addr, 2, 0)?;

// NON-BLOCKING service every frame (no waiting):
while let Some(event) = host.service()? {
    match event {
        Event::Connect { .. } => {}
        Event::Receive { packet, channel_id, .. } => { /* packet.data() */ }
        Event::Disconnect { .. } => {}
    }
}

// Send:
//   reliable:   Packet::reliable(&data), channel 0
//   real time:  Packet::unreliable(&data) (sequenced), channel 1
//   NEVER use the UNSEQUENCED flavour for input/snapshots.
```

### Transport rules

- **Pinned version:** `rusty_enet` (exact `=0.4.x` in `Cargo.toml`) implementing
  ENet 1.3.18. Not upgraded without a decision.
- **Channels:** 0 reliable for events/control; 1 unreliable sequenced for
  input/snapshots.
- **Unreliable sequenced:** no `UNSEQUENCED`. ENet discards old/out-of-order
  packets in that mode.
- **No own ACK:** reliability and retransmission are ENet's.
- **Standard allocator:** no own pool until measured (V-12).
- **`peerCount = 10`:** 9 remote + 1 transient slot. The player limit stays 10;
  the extra slot is not a player.
- **`duplicatePeers`:** independent session-layer parameter; unchanged without
  justification.
- **Three different limits:**
  1. Network MTU/datagram.
  2. Real-time payload (input/snapshot): ≤ 1200 B.
  3. Reassembled reliable message: may exceed 1200 B because ENet fragments it;
     it has its own application limit (provisional 64 KiB, fixed in `13a-3`).
- **Authentication:** 128-bit session token from the system CSPRNG
  (`getrandom`); the invite code identifies, it does not authenticate; the
  token is not broadcast; no encryption in v1 (document the limitations).
- **Because `rusty_enet` is a transpilation**, `13a-4` adds interoperability
  evidence: the Rust host and a C ENet 1.3.18 client (built from the frozen
  reference only inside the test job) exchange both channels, and the
  protocol decoders are fuzzed.

### Integrating ENet (task `13a-1`)

1. Add `rusty_enet` with the exact pinned version to `crates/openstrike/Cargo.toml`.
2. Wrap it in the `openstrike-net` crate (`C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`); no other module imports `rusty_enet`.
3. Windows 7: pass the import-table gate (it needs `ws2_32` and `winmm`
   equivalents only).
4. No vendoring and no download in CI: the crate comes from the locked
   registry source; `cargo deny` checks licence and advisories.
5. Verify that service calls never block the frame.
