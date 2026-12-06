// Copyright (c) 2026 OpenStrike Project
// audio_dummy.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! The mixer with the `dummy` driver (`M-8`).
//!
//! CI has no sound card, so `SDL_AUDIODRIVER=dummy` is the only way to open a
//! device and play a WAV. Its own process, so the variable cannot race another
//! test.
//!
//! The WAV fixture is generated here on purpose: the committed
//! `assets/sounds/test.wav` has a zeroed 44-byte header (no `RIFF`/`WAVE`, see
//! finding `F-36`), so `Mix_LoadWAV` rejects it. Proving the mixer works must
//! not depend on an asset that is broken; `M-8` does not ship sound assets.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use std::path::{Path, PathBuf};

use openstrike::platform::audio::{Audio, SoundId, AUDIO_CHANNELS, MAX_SOUNDS};

#[global_allocator]
static ALLOCATOR: counting_alloc::CountingAlloc = counting_alloc::CountingAlloc;

/// Writes a valid 16-bit mono PCM WAV: 50 ms of a square wave at 44.1 kHz.
fn write_test_wav(path: &Path) -> std::io::Result<()> {
    const RATE: u32 = 44_100;
    const FRAMES: u32 = 2_205;
    const AMPLITUDE: i16 = 8_000;

    let data_len = FRAMES * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    bytes.extend_from_slice(&2_u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for frame in 0..FRAMES {
        let sample = if (frame / 50) % 2 == 0 {
            AMPLITUDE
        } else {
            -AMPLITUDE
        };
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, &bytes)
}

/// A path in the system temp folder (never inside the project).
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

#[test]
fn the_dummy_driver_opens_thirty_two_channels_and_plays_a_wav() {
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let sdl = sdl2::init().expect("SDL2 must initialise");
    let mut audio = Audio::new(&sdl);

    assert!(
        audio.is_enabled(),
        "the dummy driver must open a device (SDL_AUDIODRIVER=dummy)"
    );
    assert_eq!(audio.channel_count(), AUDIO_CHANNELS);
    assert_eq!(AUDIO_CHANNELS, 32, "sistemas/04_AUDIO.md §2");
    assert_eq!(audio.sound_count(), 0);

    let fixture = temp_path("openstrike_m8_test.wav");
    write_test_wav(&fixture).expect("the WAV fixture must be written");
    let sound = audio
        .load_wav(fixture.to_str().expect("utf-8 temp path"))
        .expect("the fixture WAV must load");
    assert_eq!(sound.index(), 0, "the first sound takes the first slot");
    assert_eq!(audio.sound_count(), 1);

    let channel = audio.play(sound).expect("the fixture WAV must play");
    assert!(
        (0..AUDIO_CHANNELS).contains(&channel),
        "channel {channel} is outside 0..{AUDIO_CHANNELS}"
    );

    // The real contract of the game loop: playing allocates nothing.
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..8 {
            let _ = audio.play(sound);
        }
    });
    assert_eq!(
        allocations, 0,
        "play made {allocations} heap allocation(s)"
    );

    // Filling every channel must not panic; the mixer just reports no channel.
    for _ in 0..AUDIO_CHANNELS * 2 {
        let _ = audio.play(sound);
    }

    // A missing file is silence plus a warning, never a crash.
    let missing = temp_path("openstrike_m8_missing.wav");
    let _ = std::fs::remove_file(&missing);
    assert_eq!(
        audio.load_wav(missing.to_str().expect("utf-8 temp path")),
        None
    );

    // An unreadable file is rejected the same way and takes no slot.
    let garbage = temp_path("openstrike_m8_garbage.wav");
    std::fs::write(&garbage, b"not a wave file at all").expect("the garbage fixture");
    assert_eq!(
        audio.load_wav(garbage.to_str().expect("utf-8 temp path")),
        None
    );
    assert_eq!(audio.sound_count(), 1, "a rejected file must not take a slot");

    // Ids that hold no sound are warnings, not panics.
    assert_eq!(audio.play(SoundId::from_index(MAX_SOUNDS - 1)), None);
    assert_eq!(audio.play(SoundId::from_index(MAX_SOUNDS + 32)), None);

    eprintln!(
        "audio-dummy: {} channel(s), {} sound(s) loaded",
        audio.channel_count(),
        audio.sound_count()
    );
    drop(audio);

    let _ = std::fs::remove_file(&fixture);
    let _ = std::fs::remove_file(&garbage);
}
