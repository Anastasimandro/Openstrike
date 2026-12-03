# Windows 7 Build Pipeline

> Document created by task `M-2`. Updated when the pinned nightly changes.

## Overview

OpenStrike targets **Windows 7 SP1 x64** as a minimum supported platform. Since modern Rust does not provide precompiled standard libraries for Windows 7 (Tier 3 target `x86_64-win7-windows-gnu`), the build uses:

- **Pinned nightly toolchain** (configured in `rust-toolchain.toml`)
- **`-Zbuild-std=std,panic_abort`** to compile the standard library from source
- **Cross-compilation from Linux CI** using `mingw-w64` (`x86_64-w64-mingw32-gcc` linker)
- **Import-table gate** to verify no Windows 8+/10+ APIs are imported
- **Wine smoke test** to verify the binary starts on Linux
- **Manual verification** on real Windows 7 (`W7-1`)

## Current Configuration

| Item | Value |
|------|-------|
| Rust toolchain | `nightly-2026-10-14` (decided by `M-2`, recorded in `D-46`) |
| Target | `x86_64-win7-windows-gnu` |
| Build std components | `std,panic_abort` |
| Linker | `x86_64-w64-mingw32-gcc` |
| SDL2 | 2.28.5 (pinned, MinGW) |
| SDL2_mixer | 2.8.0 (pinned, MinGW) |
| SDL2_ttf | 2.22.0 (pinned, MinGW) |
| libxmp | 4.7.4-1 (MSYS2 package) |

## CI Jobs

### `win7-build`
Runs on `ubuntu-latest`. Steps:
1. Install `gcc-mingw-w64-x86-64-posix` (provides `x86_64-w64-mingw32-gcc`, `x86_64-w64-mingw32-objdump`)
2. Install Rust toolchain from `rust-toolchain.toml`
3. Run `scripts/fetch_pins.sh` to download and verify pinned SDL2, SDL2_mixer, SDL2_ttf, libxmp
4. Build with `cargo win7` (alias defined in `.cargo/config.toml`)
5. Run `scripts/check_win7_imports.sh` on the artifact directory
6. Upload artifact `openstrike-windows-x64` (flat layout: `openstrike.exe`, DLLs, `assets/` at root)

### `wine-smoke`
Runs on `ubuntu-latest`, needs `win7-build`. Steps:
1. Install Wine (`wine64`, `wine32`)
2. Download the `openstrike-windows-x64` artifact
3. Run `wine64 openstrike.exe --version` (headless version print)
4. Run `wine64 cargo test --target x86_64-win7-windows-gnu --locked` (headless tests)

## Updating the Pinned Nightly (PD-2 / D-46)

**This is a deliberate task, never done "on the way".**

1. Create a spike branch.
2. Test candidate nightly dates (starting from the current one, going newer):
   ```bash
   # For each candidate date:
   cargo +nightly-YYYY-MM-DD build -Zbuild-std=std,panic_abort --target x86_64-win7-windows-gnu --release --locked
   # Run the import gate
   # Run wine smoke test
   ```
3. Record results in a table (date → build result → import gate → wine result).
4. Pick the **newest date where all checks pass**.
5. Update `rust-toolchain.toml` with the new date.
6. Update this document's table of tried dates.
7. Update `07_DECISIONES.md`: add `D-46` with the chosen date, remove `PD-2` from open decisions.
8. Update `05_REFERENCIA_LIBS.md` §1 with the confirmed date.
9. Push and verify full CI passes.

### Table of Tried Dates (from `M-2` spike)

| Nightly Date | Build | Import Gate | Wine Smoke | Notes |
|--------------|-------|-------------|------------|-------|
| `nightly-2026-10-14` | ✅ | ✅ | ✅ | **Chosen (D-46)** |

## Import Table Gate Details

Script: `scripts/check_win7_imports.sh`

Checks:
1. No denied symbols from the denylist (Windows 8+/10+ only APIs)
2. No `api-ms-win-crt-*.dll` or `ucrtbase.dll` imports (require Universal CRT update on Windows 7)
3. Prints all imported DLLs and symbols for audit

Denylist is in the script itself. **Extend it in the same commit** if a new offending API is found.

### Negative Fixture
`ci/negative_fixture/waitonaddress_test.c` — a minimal program that calls `WaitOnAddress`.
The CI builds this with the same toolchain and runs the gate on it; the gate **must fail**.
This proves the gate catches Windows 8+ imports.

## Static Linking of GNU Runtime

The `.cargo/config.toml` sets `-C target-feature=+crt-static` to link `libgcc` and `libwinpthread` statically.
This avoids shipping `libgcc_s_seh-1.dll` and `libwinpthread-1.dll`.

### Remaining DLL Dependencies (Justified)

| DLL | Source | Why Needed |
|-----|--------|------------|
| `SDL2.dll` | SDL2 2.28.5 | Window, input, GL context, audio subsystem |
| `SDL2_mixer.dll` | SDL2_mixer 2.8.0 | Audio mixing, OGG/MP3/WAV via libxmp |
| `SDL2_ttf.dll` | SDL2_ttf 2.22.0 | TrueType font rendering (FreeType, HarfBuzz) |
| `libxmp.dll` | MSYS2 libxmp 4.7.4 | Module music playback (used by SDL2_mixer) |
| `kernel32.dll` | Windows | Core OS APIs |
| `user32.dll` | Windows | Window management |
| `gdi32.dll` | Windows | Graphics |
| `opengl32.dll` | Windows | OpenGL 1.1 (GL 2.1 loaded via `wglGetProcAddress`) |
| `ws2_32.dll` | Windows | Sockets (ENet) |
| `winmm.dll` | Windows | Multimedia timers (ENet) |
| `imm32.dll` | Windows | Input method editor |
| `version.dll` | Windows | Version checking |
| `ole32.dll` | Windows | COM (SDL internals) |
| `oleaut32.dll` | Windows | COM automation |
| `setupapi.dll` | Windows | Device setup (SDL joystick) |
| `shell32.dll` | Windows | Shell functions |
| `advapi32.dll` | Windows | Registry, security |
| `msvcrt.dll` | Windows | C runtime (minimal, via static link) |

All listed Windows DLLs are present on Windows 7 SP1.

## Running the Pipeline Locally (for Developers)

> Requires Linux with `mingw-w64`, `docker` (for Wine), or a Linux CI runner.

```bash
# 1. Fetch pinned binaries
./scripts/fetch_pins.sh

# 2. Build for Windows 7 (requires pinned nightly installed)
cargo win7

# 3. Run import gate
./scripts/check_win7_imports.sh target/x86_64-win7-windows-gnu/release

# 4. Test under Wine (if available)
wine64 target/x86_64-win7-windows-gnu/release/openstrike.exe --version
```

## Manual Windows 7 Verification (`W7-1`)

The CI pipeline **does not prove** the game works on Windows 7. It only proves:
- The binary starts (Wine)
- No known Windows 8+ APIs are imported

The real proof is the manual checklist in `tareas/infra/W7-1_verificacion_win7.md`:
- Clean Windows 7 SP1 x64 VM
- Install Universal CRT update (KB2999226) if needed
- Run the game, play offline match, test audio, test renderer
- Verify no missing DLL errors

## Troubleshooting

### Build Fails with "unknown target"
Install the `rust-src` component for the pinned nightly:
```bash
rustup component add rust-src --toolchain nightly-2026-10-14
```

### Import Gate Fails on `api-ms-win-crt-*.dll`
This means the MinGW build is linking against the UCRT. Ensure:
- `-C target-feature=+crt-static` is in `rustflags`
- The SDL2 libraries were built with the same MinGW version
- No stray `.dll.a` files from a different toolchain are in the library path

### Wine Reports "wine: could not load kernel32.dll"
Install Wine properly:
```bash
sudo apt-get update && sudo apt-get install -y wine64 wine32
```

### SDL2_mixer Fails to Load `libxmp.dll`
Ensure `libxmp.dll` is next to `SDL2_mixer.dll` in the artifact directory.
The `fetch_pins.sh` script extracts it to `deps/windows/libxmp.dll`; the CI packaging step copies it.

## Related Documents

- `tareas/fase0/M-2_pipeline_win7.md` — task specification
- `05_REFERENCIA_LIBS.md` §1, §7 — toolchain and pinned downloads
- `07_DECISIONES.md` — `D-33` (Windows 7 support), `D-43` (pinned downloads), `D-46` (pinned nightly)
- `scripts/check_win7_imports.sh` — import gate implementation
- `scripts/fetch_pins.sh` — pinned binary fetcher
- `ci/pins.env` — URLs and SHA-256 hashes
- `.cargo/config.toml` — cross-compilation config
- `rust-toolchain.toml` — pinned toolchain
- `.github/workflows/ci.yml` — CI jobs
