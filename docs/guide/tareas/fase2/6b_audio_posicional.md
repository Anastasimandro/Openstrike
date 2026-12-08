# 6b — Positional audio

## 1. Identification

- ID: `6b` · Phase 2 · Status: ✅ implemented (repo `0.0.17`, guide `3.9.1`)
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

Scope implemented, criteria verified one by one, tests recorded, documentation
updated, report written and **stop**. Do not start another task.

---

## 16. Result

- **Status:** ✅ implemented (repo `0.0.17`, guide `3.9.1`, 2026-12-08).
- **Commits:** `f09fe2e` (implementation) and `1066412` (the CI fixes below).
- **CI:** `Rust CI` run **`48046403423`** on `1066412`: **every job green**
  (`fmt`, `clippy`, `Tests (Linux)`, `Tests (Windows)`, `miri`, `deny`,
  `no-alloc`, `GL smoke`, `ASan`, `Fuzz smoke`, `Windows 7 Build` with the import
  gate, `Wine Smoke Test`, `version-check`, `Legacy C Build`).
  `BUILD: C:\Users\A\Proyectos\openstrike-juego\v0.0.17_2026-12-08_run-48046403423`.
- **First run `48042247764` (on `f09fe2e`) was red, and this is what it caught:**
  12 `clippy -D warnings` errors of the new surface (`doc_link_code` on the
  `channel_entity` doc, `absurd_extreme_comparisons` on `>= SILENT_DISTANCE`,
  three `suboptimal_flops`, one `needless_range_loop`, six
  `missing_const_for_fn`) and one **real bug**: `distance_value(f32::INFINITY)`
  returned 0 because the finiteness guard ran first, so an infinitely far sound
  would have been played at full volume instead of silence. The second commit
  fixes all thirteen; the session machine has no MSVC linker and the project
  builds only on GitHub (AGENTS §6), so nothing was compiled locally.
- **Files**
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\audio.rs`
    (the only file with code; `M-8`'s API is unchanged)
  - `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\audio_positional.rs`
    (new)
- **API added:** `Position` (`angle: i16`, `distance: u8`, `FRONT`,
  `is_silent`, `from_relative`), `angle_degrees`, `distance_value`,
  `EntityId`, `MAX_CHANNELS`, `SILENT_DISTANCE`, `MAX_AUDIBLE_DISTANCE`,
  `ANGLE_FULL_TURN`, `SURFACE_MATERIALS`, `SurfaceMaterial` (`ALL`, `index`,
  `from_material_name`), `SurfaceSounds`, and on `Audio`:
  `play_positioned`, `play_step`, `play_jump`, `set_position`,
  `set_entity_position`, `channel_entity`, `release_channel`,
  `release_entity`, `positioned_channels`, `surface_sounds`,
  `surface_sounds_mut`. `play` keeps `&self` and never positions.
- **Acceptance criteria**
  1. *Right/left*: `an_angle_uses_the_mixer_convention` (90 / 270) and
     `a_sound_on_the_right_is_heard_on_the_right` on `from_relative`.
  2. *Behind vs front*: 180 vs 0 in the same two tests.
  3. *Distance*: `the_distance_fades_to_silence` — 0 at the listener, ~128 half
     way, `SILENT_DISTANCE` at 1500 u and beyond, `is_silent()` true there.
  4. *UI/radio*: `Audio::play` registers no entity; `audio_positional.rs`
     asserts `channel_entity(ui_channel) == None` and that the table does not
     change.
  5. *Channels*: `the_channel_table_has_one_slot_per_mixer_channel` (32); the
     dummy test plays 40 sounds and asserts `positioned_channels() <= 32`, and
     `release_entity` frees the slot (no leak). Allocation: 64 repositionings and
     8 positional plays make **0** heap allocations. Frame cost was not
     measured (no renderer on the session machine).
  6. *Common gates*: delegated to CI (`fmt`, `clippy -D warnings`, tests on
     Linux and Windows, `win7-build` incl. the import gate, `no_alloc`
     unchanged because no core code changed).
- **Tests**
  - `crates/openstrike/src/platform/audio.rs`: 11 unit tests of the angle,
    the wrap, the distance, `from_relative`, the yaw, the material names, the
    surface fallback, the table size and the disabled instance.
  - `crates/openstrike/tests/audio_positional.rs`: one process with
    `SDL_AUDIODRIVER=dummy`, a generated 1 s PCM WAV in the system temp folder
    (finding `F-36`), the channel/entity table, the allocation counters, the
    32-channel bound, the release path and the unpositioned UI sound.
- **Findings**
  - §9 step 2 asks for the pure helpers "in
    `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`, tested", but §7
    allows no new core file and no edit to `core/src/lib.rs`. The helpers live in
    `platform/audio.rs` and reuse `openstrike_core::math` (`sin_deg`, `cos_deg`,
    `atan2_deg`, `Vec3`), so the `libm` rule of `sistemas/04_AUDIO.md` §3 holds
    and the tests that cover them are unit tests of the same module plus the
    integration test. Moving them into the core is a one-file change once a task
    with core in its §7 owns it.
  - `main.rs` (outside §7) still plays only the single test WAV, so no gameplay
    step or jump is wired yet; the call sites belong to the tasks that own the
    input loop, and `assets/sounds/**` still has no usable WAV (`F-36`).
  - The map format carries no surface-material field, only `MapFace::texture`;
    `SurfaceMaterial::from_material_name` recognises the four families on that
    name (the optional field of §7 was therefore not added).

