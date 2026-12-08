// Copyright (c) 2026 OpenStrike Project
// audio_positional.rs is part of OpenStrike.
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

//! Positional audio with the `dummy` driver (`6b`).
//!
//! Its own process, so `SDL_AUDIODRIVER` cannot race another test (the same
//! rule as `audio_dummy.rs`). The fixture is generated in the system temp
//! folder: `assets/sounds/test.wav` is not a WAV file (finding `F-36`), and
//! this test is about the positioning, not about the assets.
//!
//! What is proved here, with a real mixer open:
//!
//! - a positional sound registers the entity of its channel and a later
//!   [`Audio::set_entity_position`] moves that channel and no other;
//! - positioning and playing allocate nothing, so both can run inside the tick;
//! - the table never holds more than the 32 channels of the mixer, releases
//!   its slots (no leak) and leaves interface sounds — played with
//!   [`Audio::play`] — unpositioned;
//! - a surface without a sound of its own plays the default one.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use std::path::{Path, PathBuf};

use openstrike::platform::audio::{
    Audio, EntityId, Position, SurfaceMaterial, SurfaceSounds, AUDIO_CHANNELS,
    MAX_AUDIBLE_DISTANCE, SILENT_DISTANCE,
};
use openstrike_core::math::Vec3;

#[global_allocator]
static ALLOCATOR: counting_alloc::CountingAlloc = counting_alloc::CountingAlloc;

/// Writes a valid 16-bit mono PCM WAV: one second of a square wave at 44.1 kHz.
///
/// One second on purpose: the test asserts that a channel is still playing
/// while it is repositioned, so the fixture must outlast the test.
fn write_test_wav(path: &Path) -> std::io::Result<()> {
    const RATE: u32 = 44_100;
    const FRAMES: u32 = RATE;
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
fn positioned_sounds_follow_their_entity_and_allocate_nothing() {
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let sdl = sdl2::init().expect("SDL2 must initialise");
    let mut audio = Audio::new(&sdl);
    assert!(audio.is_enabled(), "the dummy driver must open a device");
    assert_eq!(audio.channel_count(), AUDIO_CHANNELS);
    assert_eq!(audio.positioned_channels(), 0, "nothing plays yet");

    let fixture = temp_path("openstrike_6b_step.wav");
    write_test_wav(&fixture).expect("the WAV fixture must be written");
    let step = audio
        .load_wav(fixture.to_str().expect("utf-8 temp path"))
        .expect("the fixture WAV must load");

    // The table only selects, it does not load: one fixture serves them all.
    {
        let sounds: &mut SurfaceSounds = audio.surface_sounds_mut();
        sounds.set_step(SurfaceMaterial::Metal, Some(step));
        sounds.set_jump(SurfaceMaterial::Metal, Some(step));
        sounds.set_default_step(Some(step));
        sounds.set_default_jump(Some(step));
    }

    let player = EntityId::new(1);
    let right = Position {
        angle: 90,
        distance: 64,
    };

    // Wood has no sound of its own, so the default step plays, positioned.
    let channel = audio
        .play_step(SurfaceMaterial::Wood, player, right)
        .expect("the default step sound must play");
    assert!(
        (0..AUDIO_CHANNELS).contains(&channel),
        "channel {channel} is outside 0..{AUDIO_CHANNELS}"
    );
    assert_eq!(
        audio.channel_entity(channel),
        Some(player),
        "the channel must remember its entity"
    );
    assert_eq!(audio.positioned_channels(), 1);

    // The entity moves and only its channel follows it.
    let behind = Position {
        angle: 180,
        distance: 128,
    };
    assert_eq!(
        audio.set_entity_position(player, behind),
        1,
        "the channel of the entity moves with it"
    );
    assert_eq!(
        audio.set_entity_position(EntityId::new(2), behind),
        0,
        "an entity with no channel moves nothing"
    );

    // Both calls run inside the tick: neither may touch the heap.
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..64 {
            let moved = audio.set_entity_position(player, behind);
            assert_eq!(moved, 1, "the channel stopped playing mid-test");
        }
    });
    assert_eq!(
        allocations, 0,
        "repositioning made {allocations} heap allocation(s)"
    );

    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..8 {
            let _ = audio.play_jump(SurfaceMaterial::Metal, EntityId::new(3), right);
        }
    });
    assert_eq!(
        allocations, 0,
        "playing a positional sound made {allocations} heap allocation(s)"
    );

    // More sounds than channels: the mixer reports no channel, the table never
    // grows past the mixer's 32.
    for entity in 0..40_u16 {
        let _ = audio.play_step(
            SurfaceMaterial::Metal,
            EntityId::new(entity),
            Position {
                angle: 270,
                distance: 10,
            },
        );
    }
    let tracked = audio.positioned_channels();
    assert!(
        tracked <= usize::try_from(AUDIO_CHANNELS).expect("32 channels fit a usize"),
        "{tracked} positional channels in a table of {AUDIO_CHANNELS}"
    );

    // Releasing an entity frees its slot: no channel leak.
    assert!(
        audio.release_entity(player) >= 1,
        "the player had a channel"
    );
    assert_eq!(
        audio.channel_entity(channel),
        None,
        "the released channel is out of the table"
    );

    // Interface and radio sounds use `play`, which registers no entity.
    let before = audio.positioned_channels();
    if let Some(ui_channel) = audio.play(step) {
        assert_eq!(
            audio.channel_entity(ui_channel),
            None,
            "an interface sound must not be positioned"
        );
    }
    assert_eq!(audio.positioned_channels(), before);

    // At the audible cutoff the position is silence (`sistemas/04_AUDIO.md` §3).
    let far = Position::from_relative(Vec3::new(0.0, 0.0, -MAX_AUDIBLE_DISTANCE), 0.0);
    assert_eq!(far.distance, SILENT_DISTANCE);
    assert!(far.is_silent());

    eprintln!(
        "audio-positional: {} channel(s), {} tracked, {} sound(s) loaded",
        audio.channel_count(),
        audio.positioned_channels(),
        audio.sound_count()
    );
    drop(audio);
    let _ = std::fs::remove_file(&fixture);
}
