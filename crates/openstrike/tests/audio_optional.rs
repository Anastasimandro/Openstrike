// Copyright (c) 2026 OpenStrike Project
// audio_optional.rs is part of OpenStrike.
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

//! Audio is optional (`M-8`, decision `D-39`, finding `F-25`).
//!
//! Its own process, so `SDL_AUDIODRIVER` cannot race another test: an unknown
//! driver must leave the game running with every audio call as a no-op
//! instead of aborting at start-up like the legacy `main.c` did.

use openstrike::platform::audio::{Audio, SoundId};

/// A driver name no SDL2 build can resolve.
const UNKNOWN_DRIVER: &str = "openstrike_no_such_audio_driver";

#[test]
fn an_unusable_driver_disables_audio_instead_of_aborting() {
    std::env::set_var("SDL_AUDIODRIVER", UNKNOWN_DRIVER);
    let sdl = sdl2::init().expect("SDL2 must initialise");
    let mut audio = Audio::new(&sdl);

    assert!(
        !audio.is_enabled(),
        "the driver '{UNKNOWN_DRIVER}' does not exist: audio must be disabled"
    );
    assert_eq!(audio.channel_count(), 0, "no device, no mixing channels");
    assert_eq!(audio.sound_count(), 0);

    // Every call is a no-op: no panic, no error path out of the process.
    assert_eq!(audio.load_wav("no_such_folder/no_such_file.wav"), None);
    assert_eq!(audio.sound_count(), 0);
    assert_eq!(audio.play(SoundId::from_index(0)), None);
    assert_eq!(audio.play(SoundId::from_index(usize::MAX)), None);

    // Dropping a disabled instance must not touch the mixer or the driver.
    drop(audio);
    eprintln!("audio-optional: disabled instance survived load/play/drop");
}
