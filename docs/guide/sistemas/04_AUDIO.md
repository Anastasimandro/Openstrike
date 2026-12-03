# 04_AUDIO — SDL2_mixer, channels and positional sound

> System 6. Tasks: `M-8` (port of `6a`), `6b`.
> API and code pattern: `05_REFERENCIA_LIBS.md`.

---

## 1. Goal

Functional, light audio: steps, jumps, shots, reloads, impacts, grenades, radio
and ambience. No mandatory music in v1.

## 2. Integration

- SDL audio subsystem in addition to video/events.
- Open at 44100 Hz, default format, 2 channels, 2048 samples.
- Allocate 32 mixing channels; at most 32 simultaneous sounds.
- Load WAVs at start; never in the game loop.
- Free chunks and close audio on shutdown (RAII `Drop`).
- Check every result and log the mixer error text.
- **Audio is optional (`D-39`):** if no audio device exists, if the device is busy,
  or if the mixer fails to open, the game logs one warning and continues
  **without sound**. Every audio function becomes a no-op in that state. This
  fixes finding F-25 (the C build exited when `audio_init()` failed).

## 3. Positional sound (6b)

- `set_position(channel, angle, distance)`.
- Angle 0–360 relative to the camera; 0 = front, 90 = right.
- Distance 0–255; 255 = silence.
- The C function returns 0 on error (opposite to other SDL functions): the Rust
  wrapper converts it to a `Result`.
- Apply only to active sounds, not to all channels.
- Per-entity management with a fixed array `channel_entity[32]`.
- No positioning for interface or radio sounds.
- Angle and distance use `libm` (determinism is not required for audio, but the
  same helpers are reused).

## 4. Sounds per surface

- Step/jump varies with the floor material (stone, metal, wood, sand).
- In v1 it may be derived from the geometry or from a material field; if it does
  not exist, use a default sound.
- Never block the tick waiting for the mixer.

## 5. Assets

- WAV format for v1; avoid complex decoding.
- Own sources or CC0/CC-BY compatible with GPLv3.
- Stable names: `assets/sounds/<category>/<name>.wav`.
- If a file is missing, warn and use silence; do not crash.
- No Valve sounds.

## 6. Budget

- 32 channels maximum.
- No more than one heavy positional sound per entity and event.
- Avoid unnecessary overlaps (for example, steps every tick).
- Audio must not be the cause of FPS drops.

## 7. Tests

- `M-8`: with no audio device (`SDL_AUDIODRIVER=dummy` and also a deliberately
  invalid driver) the game starts and exits cleanly; with the dummy driver a
  test WAV plays without error.
- `6b`: a sound on the right/left/behind is heard on the correct channel and
  fades with distance.
- Closing the game leaves no audio hanging.
- Windows and Linux build and play.

## 8. Related documents

- `05_REFERENCIA_LIBS.md` — SDL2_mixer and `Mix_SetPosition`.
- `tareas/fase0/M-8_audio.md`
- `tareas/fase2/6a_audio_init.md` (legacy)
- `tareas/fase2/6b_audio_posicional.md`
