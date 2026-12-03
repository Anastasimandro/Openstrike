# 6b — Positional audio

## 1. Identification

- ID: `6b` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/6b_audio_posicional.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add positional audio with `set_position` and footstep/jump variation by surface, managing the 32 fixed channels without affecting performance.

## 3. Context and initial state

- `M-8` left the audio layer (optional, 32 channels, WAV loading) working.
- There are no positional sounds and no surface map; the player moves in a 3D world with a first-person camera.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\04_AUDIO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\audio.rs`

## 5. Dependencies

- `M-8` ✅ (Rust port of the legacy `6a`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Positional sound for world sounds with `Channel::set_position(angle, distance)` (the C function returns 0 on error — the Rust wrapper converts it to a `Result`).
- Angle relative to the camera, normalised to 0–360 (0 = front, 90 = right); distance scaled to 0–255 (255 = silence), never raw world units.
- A fixed array `channel_entity: [EntityId; 32]` to know what plays on each channel; position only the active channels.
- Footstep/jump sounds per material (stone, metal, wood, sand) with a default fallback.
- Interface and radio sounds are **not** positioned.
- When audio is disabled, every call is a no-op.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\audio.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\mod.rs` (an optional surface-material field only if the map format already carries it; otherwise use the default)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\audio_positional.rs`

## 8. Out of scope

- Voice, microphone or streaming.
- Reverb, occlusion or advanced mixing.
- Weapon/grenade sounds (`8*`/`9*`).
- Changing the number of channels.

## 9. Implementation plan

1. Read `platform/audio.rs` and the positional-sound section of `05_REFERENCIA_LIBS.md`.
2. Add the angle/distance helpers (pure functions in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`, tested) and the channel table.
3. Add the surface table and the default fallback.
4. Test with the dummy driver.

## 10. Acceptance criteria

- [ ] A sound on the right is heard on the right, on the left on the left (angle test of the pure function).
- [ ] A sound behind is distinguishable from one in front.
- [ ] Distance attenuates and at 255 nothing is heard.
- [ ] UI/radio sounds are not positioned.
- [ ] No more than 32 channels are used; no channel leaks or FPS drops.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Unit tests of the angle/distance maths (including wrap-around at 0/360); dummy-driver playback test; no-alloc test for the positioning call.

## 12. Risks and findings

- The mixer's position call reports errors with the opposite return convention to other SDL calls.
- The angle must be normalised to 0–360 and the distance scaled to 0–255.
- Without a material, use the default sound; never crash.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/04_AUDIO.md`: only if the behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

