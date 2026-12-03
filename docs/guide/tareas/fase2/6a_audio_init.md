# 6a — Audio init

## 1. Identification

- ID: `6a` · Phase 2 · Status: ✅ completed in the legacy C — Rust port: `M-8`
- File: `tareas/fase2/6a_audio_init.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Initialise SDL2_mixer at start-up, reserve 32 channels, load WAVs at start and play a test sound, with clean shutdown and controlled errors.

## 3. Context and initial state

- SDL2_mixer was planned in the stack but there was no audio module; `main.c` initialised SDL for video/events; there were no definitive sound assets.
- **Audit finding F-25:** a failed `audio_init()` makes the legacy `main` exit. Only a missing WAV degrades gracefully. The Rust port (`M-8`) makes the whole audio layer optional (`D-39`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\04_AUDIO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\audio\audio.c`

## 5. Dependencies

- None.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Audio module: init (44100 Hz, default format, 2 channels, 2048 samples), 32 channels, WAV loading, play on the first free channel, free and shutdown.
- A test sound played at start-up.
- Errors logged with the mixer error text.
- CI: SDL2_mixer development files on Linux; SDL2_mixer + `libxmp` for Windows.

## 7. Allowed files

- Legacy C: `src/audio/audio.c/h`, `main.c`, `CMakeLists.txt`, `.github/workflows/build.yml`, `assets/sounds/`.
- Rust port: see `M-8`.

## 8. Out of scope

- Positional sound (`6b`), settings volumes (`11`), music.

## 9. Implementation plan

1. Read `main.c` and the CMake; add the audio subsystem.
2. Write the audio module; load the test WAV; play it.
3. Update CMake and CI for SDL2_mixer.

## 10. Acceptance criteria

- [ ] The game starts with the audio initialised and plays the test sound.
- [ ] A missing WAV does not crash.
- [ ] Audio is shut down cleanly.
- [ ] Linux and Windows build in CI.

## 11. Tests

- CI build in both jobs; run the game and listen to the test sound.

## 12. Risks and findings

- On Windows SDL2_mixer needs `libxmp.dll`; the legacy CI downloaded it without a checksum (F-27).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task; the Rust port is `M-8`.

---

## Legacy result (C implementation)

Done in the legacy C with CI green (`audio.c/h`, 32 channels, test WAV). The audit found the fatal-init bug (F-25) and the unpinned downloads (F-27); both are owned by `M-8`.

