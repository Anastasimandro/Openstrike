# M-8 — Audio port with non-fatal initialisation

## 1. Identification

- ID: `M-8` · Phase 0 — Foundations and Rust migration · Status: ✅ done (repo `0.0.12`, 2026-12-06)
- File: `tareas/fase0/M-8_audio.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port the audio module so that audio is **optional**: initialisation never aborts the game, every call is a no-op when no device is open, and shipping SDL2_mixer for Windows is pinned and checked.

## 3. Context and initial state

- Legacy `audio.c`: `Mix_OpenAudio(44100, default format, 2, 2048)`, `Mix_AllocateChannels(32)`, `audio_cargar_wav`, `audio_reproducir` (first free channel), `audio_liberar_chunk`, `audio_shutdown`.
- **Bug F-25:** the legacy `main.c` exits when `audio_init()` fails. The old task `6a` promised graceful degradation only for a missing WAV.
- SDL2_mixer 2.8.0 for MinGW needs `libxmp.dll`; the legacy CI downloaded both without checksums (F-27). `M-2` created the pinning mechanism.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\04_AUDIO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\audio\audio.c`
- `C:\Users\A\Proyectos\Openstrike\assets\sounds\`

## 5. Dependencies

- `M-7` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\audio.rs`: `Audio::new(&Sdl) -> Audio` that **cannot fail** (returns a disabled instance and logs one warning on any error); `Audio::is_enabled()`, `load_wav(path) -> Option<SoundId>` (missing file → warning, `None`), `play(SoundId)`, 32 channels, cleanup in `Drop`.
- Fixed-capacity sound table (no heap in `play`).
- Tests in CI Linux with `SDL_AUDIODRIVER=dummy` (device opens, a test WAV plays without error) and with an invalid driver name (instance disabled, all calls no-ops, no panic).
- Add `libxmp` and SDL2_mixer entries to `ci/pins.env` and make the Windows packaging step copy them next to the exe; extend the import gate to those DLLs.
- A startup self-test binary mode (`--audio-selftest`) used by CI.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\audio.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\Cargo.toml` (feature `mixer` of `sdl2`), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\**`
- `C:\Users\A\Proyectos\Openstrike\ci\pins.env`, `C:\Users\A\Proyectos\Openstrike\scripts\fetch_pins.sh`, `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`

## 8. Out of scope

- Positional sound (`6b`), settings volumes (`11`).
- New sound assets.
- Main loop integration beyond calling `Audio::new` (`M-9`).

## 9. Implementation plan

1. Read `audio.c`; write `Audio` with the "never fails" contract first.
2. Add the dummy-driver tests and the invalid-driver test.
3. Add the pinned Windows DLLs and the gate.

## 10. Acceptance criteria

- [ ] With no audio device or a bad driver the process starts, logs one warning and keeps running (test).
- [ ] With the dummy driver a WAV plays and the channel count is 32.
- [ ] A missing WAV returns `None` and a warning, never a crash.
- [ ] `play` allocates nothing (`no_alloc`).
- [ ] SDL2_mixer and `libxmp.dll` come from pinned URLs with SHA-256 and pass the Windows 7 import gate.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike` on Linux CI (dummy driver) and the `win7-build`/`wine-smoke` jobs.

## 12. Risks and findings

- The Linux CI runner has no sound device; the dummy driver is the only way to test open/play.
- Closing the audio device twice crashes some drivers; `Drop` must be idempotent.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part B row; finding F-25 closed.
- `sistemas/04_AUDIO.md`: only if the behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-9`.

---

## 16. Result

- **Commit:** `b95aebc` (`M-8: optional audio ported from the frozen C module (0.0.12)`), repo `0.0.12`.
- **CI:** run `47641327602` — green in every job: Generate lockfile, Version check, Format, Lint (clippy), Tests (Linux), Tests (Windows), Miri, Deny, Fuzz smoke, GL smoke, Legacy C Build, Windows 7 Build, Wine Smoke.
- **Files:**
  - `crates/openstrike/src/platform/audio.rs` (new: `Audio`, `SoundId`, the five constants)
  - `crates/openstrike/src/platform/mod.rs` (`pub mod audio`, module doc)
  - `crates/openstrike/tests/audio_optional.rs` (new), `crates/openstrike/tests/audio_dummy.rs` (new)
  - `.github/workflows/ci.yml` (the import-table gate moved after packaging, so it sees the shipped DLLs)
  - `VERSION`, `Cargo.toml`, `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`, this file
- **Criteria:**
  - [x] **No device / bad driver: the process starts, logs one warning and keeps running.** `tests/audio_optional.rs` with `SDL_AUDIODRIVER=openstrike_no_such_audio_driver`: `is_enabled()` false, `channel_count()` 0, `load_wav` and `play` return `None`, `drop` clean.
  - [x] **Dummy driver: a WAV plays and the channel count is 32.** `tests/audio_dummy.rs` with `SDL_AUDIODRIVER=dummy`: 32 channels, a generated 50 ms PCM WAV loads into slot 0 and plays on channel `0..31`; both tests also pass on the Windows runner.
  - [x] **A missing WAV returns `None` and a warning, never a crash.** A missing path and a garbage file both return `None` and take no table slot.
  - [x] **`play` allocates nothing.** The counting allocator measures 0 allocations over 8 plays.
  - [x] **Pinned DLLs + Windows 7 gate.** `SDL2_mixer` and `libxmp` were already pinned in `ci/pins.env` (`M-2`) and copied next to the exe (`M-7`); the gate now runs on the packaged artifact and reports **5 binaries** (`SDL2.dll`, `SDL2_mixer.dll`, `SDL2_ttf.dll`, `libxmp.dll`, `openstrike.exe`) → `PASS`.
  - [x] **Common gates.** clippy `-D warnings` clean, tests green on Linux and Windows, Windows 7 build green with the gate, `no_alloc` of the core still green, no `unsafe` added (the core is untouched).
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.12_2026-12-06_run-47641327602` (exe, the four DLLs, `assets/`, `BUILD.json`).
- **Findings:**
  - **`F-36` (new): the committed `assets/sounds/test.wav` is not a WAV.** Its 44-byte header is zeroed — no `RIFF`/`WAVE`, `file` reports "data" — so `Mix_LoadWAV` rejects it. Fixing it is an asset change, outside this task ("new sound assets" are out of scope); the `audio_dummy` test therefore generates a valid fixture in the system temp folder. Recorded in `03_CODIGO_MAP.md`; owner is the asset side (`6b`/assets).
  - **`--audio-selftest` not implemented (scope conflict).** Section 6 asks for a self-test *binary mode*, but section 7 (allowed files) does not include `crates/openstrike/src/main.rs`, and touching code outside the allowed files is forbidden (`AGENTS.md` §1). The two device tests the mode was meant to drive exist and run in CI. It needs a user decision: allow `main.rs` in `M-9` (which rewrites that file anyway) or drop the criterion.
  - `SDL2_ttf.dll` in the downloaded artifact is ≈ 65 MB (the MinGW copy of `deps/windows/SDL2_ttf`). Not audio, but it dominates the build size; out of scope here.
- **Versions:** repo `0.0.12`, `GUIDE_VERSION` `3.5.1` (unchanged).

