# BUILD — building OpenStrike on your own machine (optional)

> Created by task `I-2`. GitHub Actions is still the **only build authority**
> (`01_FLUJO_AGENTE.md` §6, `D-02`, `D-37`): a local toolchain is optional and
> nothing in this document is required to get a change merged. It exists so that
> a contributor who *wants* to build, or an agent that has to reproduce a failing
> job, does not have to reconstruct the commands from `.github/workflows/ci.yml`.
>
> Every command below runs from the repository root. The user's paths contain a
> space (`openstrikeguia v2`), so **quote every path** you add.

---

## 1. Pinned versions

| Item | Value | Source of truth |
|---|---|---|
| Compiler | `nightly-2026-10-14` | `rust-toolchain.toml` (`D-46`) |
| Components | `rust-src`, `clippy`, `rustfmt`, `miri` | `rust-toolchain.toml` |
| Linux target | `x86_64-unknown-linux-gnu` | `rust-toolchain.toml` |
| Windows 7 target | `x86_64-win7-windows-gnu` (Tier 3, `-Zbuild-std=std,panic_abort`) | `.cargo/config.toml` |
| Cross linker | `x86_64-w64-mingw32-gcc` (`gcc-mingw-w64-x86-64-posix`) | `.cargo/config.toml` |
| Edition | 2021 | `Cargo.toml` |
| SDL2 | 2.28.5 (MinGW package) | `ci/pins.env` |
| SDL2_mixer | 2.8.0 (MinGW package) | `ci/pins.env` |
| SDL2_ttf | 2.22.0 (MinGW package) | `ci/pins.env` |
| libxmp | 4.7.4-1 (MSYS2 package, `libxmp.dll`) | `ci/pins.env` |
| cargo-deny | 0.14 | `ci.yml` job `deny` |
| cargo-fuzz | latest, `--locked` | `ci.yml` job `fuzz-smoke` |

`rust-toolchain.toml` and `Cargo.lock` win over this table: **if they disagree,
the table is wrong and must be corrected in the same commit.** Never bump the
nightly here — it is a task of its own (`docs/WIN7.md`).

## 2. Check the environment first (installs nothing)

```bash
scripts/bootstrap.sh              # Linux / macOS / Git Bash
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap.ps1
```

Both scripts only **look**: they print `ok` / `MISS` / `warn` per item and exit
non-zero when something required is missing. They never install a package and
never touch `rustup`. Every `MISS` line carries the command you may run yourself
(e.g. `rustup component add rust-src`); the decision and the install are yours.

## 3. Linux x64 — build, test, run

```bash
# 1. system packages (SDL2 + OpenGL development files, pkg-config)
sudo apt-get update -y
sudo apt-get install -y libsdl2-dev libsdl2-mixer-dev libsdl2-ttf-dev libgl-dev pkg-config

# 2. toolchain: rustup installs the pinned nightly from rust-toolchain.toml on
#    the first cargo command; confirm with
rustup toolchain list

# 3. build and test
cargo build --workspace --locked
cargo test --workspace --locked

# 4. run (assets are loaded relative to the working directory)
cargo build --release --workspace --locked
cd target/release && ./openstrike
```

Headless flags used by CI: `./openstrike --version` and `./openstrike --selftest`
(640 ticks, no window, no GL: it prints the time per tick).

The renderer test needs a display; CI uses Xvfb and Mesa:

```bash
sudo apt-get install -y libgl1-mesa-dri libglx-mesa0 xvfb
LIBGL_ALWAYS_SOFTWARE=1 SDL_VIDEODRIVER=x11 \
  xvfb-run -a -s "-screen 0 1280x720x24" \
  cargo test -p openstrike --locked --features gl-smoke --test gl_smoke -- --nocapture
```

## 4. Windows 10/11 — build, test, run

There are two toolchains and they are not interchangeable:

### 4.1 MSVC + vcpkg (what the `test-windows` job does)

```powershell
# once
vcpkg install sdl2:x64-windows sdl2-mixer:x64-windows sdl2-ttf:x64-windows

# every shell
$env:VCPKG_ROOT = "C:\vcpkg"
$env:VCPKGRS_DYNAMIC = "1"
$env:PATH = "C:\vcpkg\installed\x64-windows\bin;$env:PATH"

cargo test --workspace --locked --features openstrike/sdl2-vcpkg
cargo build --release --workspace --locked --features openstrike/sdl2-vcpkg
```

`VCPKGRS_DYNAMIC=1` selects the DLL triplet; without it `vcpkg-rs` looks for the
static `x64-windows-static-md` triplet, which the command above does not install.

### 4.2 MinGW + the Windows 7 target

That is the shipped binary; see §5. It also runs on Windows 10/11.

### 4.3 Running it

The four DLLs (`SDL2.dll`, `SDL2_mixer.dll`, `SDL2_ttf.dll`, `libxmp.dll`) must
sit **next to `openstrike.exe`**: Windows does not search `PATH` for them reliably
and the game has no installer. `assets/` must be reachable from the working
directory, exactly as in the packaged artifact:

```text
some-folder\
├── openstrike.exe
├── SDL2.dll, SDL2_mixer.dll, SDL2_ttf.dll, libxmp.dll
└── assets\
```

The release build has no console (`windows_subsystem = "windows"`): output goes to
`openstrike.log` next to the executable, and a panic also writes `crash.txt`.
`--version` and `--selftest` write to the file too; run them from `cmd`/PowerShell
and read the log if you expect console output.

## 5. Windows 7 cross build (`cargo win7`)

```bash
# 1. MinGW + objdump + zstd (the last one is only for the libxmp package)
sudo apt-get install -y gcc-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 zstd
#    On Windows-with-Git-Bash the equivalent is a MinGW-w64 distribution that
#    provides x86_64-w64-mingw32-gcc, plus zstd and objdump on PATH.

# 2. pinned SDL2 / SDL2_mixer / SDL2_ttf / libxmp.dll, SHA-256 verified
bash scripts/fetch_pins.sh

# 3. build. RUSTFLAGS replaces the target rustflags of .cargo/config.toml, so the
#    absolute -L paths are repeated here: rustc resolves a relative -L against the
#    package directory, not the workspace root.
export RUSTFLAGS="-D warnings -C target-feature=+crt-static \
  -L native=$PWD/deps/windows/SDL2/x86_64-w64-mingw32/lib \
  -L native=$PWD/deps/windows/SDL2_mixer/lib \
  -L native=$PWD/deps/windows/SDL2_ttf/lib"
cargo win7          # alias: build -Zbuild-std=std,panic_abort --target x86_64-win7-windows-gnu --release --locked

# 4. the import-table gate (fails on any Windows 8+ API)
bash scripts/check_win7_imports.sh target/x86_64-win7-windows-gnu/release

# 5. optional smoke run under Wine (Wine is not Windows 7)
wine64 target/x86_64-win7-windows-gnu/release/openstrike.exe --version
wine64 target/x86_64-win7-windows-gnu/release/openstrike.exe --selftest
```

`cargo win7` needs `rust-src` for the pinned nightly (`rustup component add
rust-src`). The manual checklist on a real Windows 7 machine or VM is task
`W7-1`; the details of the pipeline are in `docs/WIN7.md`.

## 6. The checks CI runs, and the local command for each

| CI job | Local command (from the repository root) |
|---|---|
| `fmt` | `cargo fmt --all --check` |
| `clippy` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| `test-linux` | `cargo test --workspace --locked` (after the §3 packages) |
| `test-windows` | `cargo test --workspace --locked --features openstrike/sdl2-vcpkg` (§4.1 env) |
| `no-alloc` | `cargo test -p openstrike-core --locked --release --test no_alloc` |
| `miri` | `cargo miri test -p openstrike-core --locked --lib --tests` |
| `deny` | `cargo deny check licenses` |
| `gl-smoke` | the `xvfb-run` command of §3 |
| `asan` | `RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=1:halt_on_error=1:detect_odr_violation=0 LIBGL_ALWAYS_SOFTWARE=1 SDL_VIDEODRIVER=x11 xvfb-run -a -s "-screen 0 1280x720x24" cargo test -p openstrike --locked --target x86_64-unknown-linux-gnu -Zbuild-std --features gl-smoke` |
| `fuzz-smoke` | `cargo fuzz run fuzz_map_load -- -max_total_time=60 -rss_limit_mb=2048` |
| `win7-build` | §5 steps 1–4 |
| `wine-smoke` | §5 step 5 |
| `version-check` | `bash scripts/check_version.sh` |
| `legacy-c` | frozen reference only: `cmake -B build -S legacy-c && cmake --build build` (never extended) |

The ASan job writes its `lsan.supp` inside the job and names system libraries
only; `docs/QUALITY.md` §2 explains the policy and reproduces the command.
`miri` needs `rustup component add miri` (already in `rust-toolchain.toml`) and a
one-time `cargo miri setup`.

## 7. One command for the whole gate

```bash
# Linux / macOS / Git Bash
scripts/bootstrap.sh --checks
```

```powershell
# Windows
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap.ps1 -Checks
```

It runs `fmt --check`, `clippy -D warnings`, the workspace tests (with the
`--features openstrike/sdl2-vcpkg` variant when `VCPKG_ROOT` is set),
the release `no_alloc` test, `cargo deny check licenses` when cargo-deny is
installed, and `scripts/check_version.sh`, printing `ok` / `FAILED` per step and
exiting non-zero if any of them failed. `cargo check-all` is the cargo part alone
(`cargo test --workspace --locked --all-targets`) for a quick loop.

The jobs that cannot run locally without their own infrastructure are *not*
silently skipped by the script: the Windows 7 build (§5), the ASan and `gl-smoke`
sandboxes (a Linux display with Mesa) and the fuzz runs are separate commands,
listed in §6.

## 8. Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `error: no such command: win7` | wrong directory: aliases live in `.cargo/config.toml` and are found from the workspace root |
| `can't find crate for 'std'` / `unknown target` | `rust-src` missing: `rustup component add rust-src` |
| `error: unable to find library -lSDL2` on Windows | vcpkg env of §4.1 not set, or the DLLs are not next to the executable |
| `pkg-config` cannot find `sdl2` | `libsdl2-dev` not installed (§3 step 1) |
| `x86_64-w64-mingw32-gcc: command not found` while `cargo win7` | MinGW missing (§5 step 1); the linker column of `.cargo/config.toml` names the binary |
| `version-check: ... != ...` | `VERSION`, the top `CHANGELOG.md` entry, `Cargo.toml` `[workspace.package] version` and `GUIDE_VERSION` drifted; fix all of them (`10_VERSIONES.md` §7) |
| a path with spaces breaks a command | quote it: `"C:/Users/A/Proyectos/openstrikeguia v2/PLAN_MAESTRO_ECC"` |

## 9. Where the guide lives

The guide the project follows is the `PLAN_MAESTRO_ECC` folder **and** its
recommended copy inside this repository at `docs/guide/`. Its `VERSION` must equal
the repository's `GUIDE_VERSION`, and the CI job `version-check` fails when it does
not (`10_VERSIONES.md` §7). When a session changes a guide document, it updates
both copies in the same commit.

## 10. Related documents

- `README.md` — what the game is, controls, flags.
- `docs/WIN7.md` — the Windows 7 pipeline, the pinned nightly, `W7-1`.
- `docs/QUALITY.md` — every gate, what it catches and its suppression policy.
- `ci/pins.env` — every external binary with its URL and SHA-256 (`D-43`).
- `05_REFERENCIA_LIBS.md` §1, §7 — toolchain, targets, pinned downloads.
- `10_VERSIONES.md` §4, §8 — version bumps and the versioned build download.
