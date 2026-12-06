// Copyright (c) 2026 OpenStrike Project
// audio.rs is part of OpenStrike.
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

//! Audio through `SDL2_mixer`, which is **optional** (`M-8`).
//!
//! `sistemas/04_AUDIO.md` §2 and decision `D-39`: a missing device, a busy
//! device or a mixer that cannot open must never abort the game.
//! [`Audio::new`] therefore cannot fail — it logs one warning and returns an
//! instance whose every call is a no-op. That is what closes finding `F-25`,
//! where the legacy `main.c` exited when `audio_init()` failed.
//!
//! The loaded WAVs live in a fixed table ([`MAX_SOUNDS`]), so [`Audio::play`]
//! never touches the heap; the mixer's 32 channels
//! ([`AUDIO_CHANNELS`]) are reserved once, at load time.
//!
//! Positional sound (`6b`) and the volume settings (`11`) build on this
//! module; neither is part of `M-8`.

use core::fmt;
use std::path::Path;

use sdl2::mixer::{self, Channel, Chunk};
use sdl2::Sdl;

/// Mixing channels reserved for the game (`sistemas/04_AUDIO.md` §2).
pub const AUDIO_CHANNELS: i32 = 32;

/// Sample rate handed to `Mix_OpenAudio` (Hz).
pub const AUDIO_FREQUENCY: i32 = 44_100;

/// Interleaved output channels: stereo.
pub const AUDIO_OUTPUT_CHANNELS: i32 = 2;

/// Samples per mixing chunk (`Mix_OpenAudio` last argument, as the legacy
/// `audio.c` used).
pub const AUDIO_CHUNK_SIZE: i32 = 2048;

/// WAVs the fixed sound table holds at once.
///
/// A slot is never recycled until the sound is dropped, because the game
/// loads its sounds once at start-up; 64 is twice the channel count and costs
/// about one kilobyte of table.
pub const MAX_SOUNDS: usize = 64;

/// Handle of a WAV loaded in the fixed sound table.
///
/// The table is checked when the id is played, so an id pointing at an empty
/// slot is a warning and `None`, never a panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SoundId(usize);

impl SoundId {
    /// A handle for the table slot `index`.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        Self(index)
    }

    /// Slot of the table this id points at.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// The mixer device plus the fixed table of loaded WAVs.
///
/// `Audio` holds no heap structure of its own: the table is an array and the
/// `Chunk` values it stores are owned by SDL. Dropping the value frees the
/// chunks and then closes the device, in that order, exactly once.
pub struct Audio {
    sounds: [Option<Chunk>; MAX_SOUNDS],
    channels: i32,
    open: bool,
}

impl Audio {
    /// Opens the mixer device and reserves [`AUDIO_CHANNELS`] channels.
    ///
    /// **Cannot fail** (`D-39`): with no device, a busy device or an unknown
    /// driver the game logs one warning and keeps running without sound. The
    /// SDL handle is taken so the caller proves SDL is alive; the mixer keeps
    /// its own context internally.
    #[must_use]
    pub fn new(_sdl: &Sdl) -> Self {
        match open_device() {
            Ok(channels) => {
                log::info!(
                    "audio device open: {AUDIO_FREQUENCY} Hz, {AUDIO_OUTPUT_CHANNELS} channels, \
                     {channels} mixing channels"
                );
                Self {
                    sounds: empty_table(),
                    channels,
                    open: true,
                }
            }
            Err(message) => {
                log::warn!("audio is disabled: {message}");
                Self {
                    sounds: empty_table(),
                    channels: 0,
                    open: false,
                }
            }
        }
    }

    /// Whether a device is open, i.e. whether the calls below do anything.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.open
    }

    /// Mixing channels the mixer allocated; 0 while audio is disabled.
    #[must_use]
    pub const fn channel_count(&self) -> i32 {
        self.channels
    }

    /// Sounds the table holds right now.
    #[must_use]
    pub fn sound_count(&self) -> usize {
        self.sounds.iter().flatten().count()
    }

    /// Loads a WAV into the first free slot of the table.
    ///
    /// A missing or undecodable file, a full table or a disabled instance all
    /// log and return `None`: the legacy `Mix_LoadWAV` path never crashes the
    /// game and neither does this one.
    #[must_use]
    pub fn load_wav(&mut self, path: &str) -> Option<SoundId> {
        if !self.open {
            log::debug!("sound '{path}' ignored: audio is disabled");
            return None;
        }
        let Some(slot) = self.sounds.iter().position(Option::is_none) else {
            log::warn!("the sound table is full ({MAX_SOUNDS}); '{path}' is not loaded");
            return None;
        };
        match Chunk::from_file(Path::new(path)) {
            Ok(chunk) => {
                self.sounds[slot] = Some(chunk);
                log::info!("sound '{path}' loaded into slot {slot}");
                Some(SoundId::from_index(slot))
            }
            Err(message) => {
                log::warn!("sound '{path}' cannot be loaded: {message}; using silence");
                None
            }
        }
    }

    /// Plays `id` on the first free channel and returns that channel.
    ///
    /// No-op (`None`) while audio is disabled, with an id that holds no sound
    /// and when every channel is busy. Allocates nothing.
    #[must_use]
    pub fn play(&self, id: SoundId) -> Option<i32> {
        if !self.open {
            return None;
        }
        let index = id.index();
        let Some(chunk) = self.sounds.get(index).and_then(Option::as_ref) else {
            log::warn!("sound id {index} holds no sound");
            return None;
        };
        match Channel::all().play(chunk, 0) {
            Ok(channel) => Some(channel.0),
            Err(message) => {
                log::warn!("the mixer cannot play sound {index}: {message}");
                None
            }
        }
    }

    /// Closes the device once; a second call is a no-op.
    ///
    /// Closing twice crashes some audio drivers (`M-8` risk note), hence the
    /// `open` guard instead of a bare `Mix_CloseAudio`.
    fn close_device(&mut self) {
        if !self.open {
            return;
        }
        self.open = false;
        self.channels = 0;
        mixer::close_audio();
        log::info!("audio device closed");
    }
}

/// The fixed table, empty, without allocating.
fn empty_table() -> [Option<Chunk>; MAX_SOUNDS] {
    core::array::from_fn(|_| None)
}

/// Opens the device and reserves the channels, or describes why it could not.
fn open_device() -> Result<i32, String> {
    mixer::open_audio(
        AUDIO_FREQUENCY,
        mixer::DEFAULT_FORMAT,
        AUDIO_OUTPUT_CHANNELS,
        AUDIO_CHUNK_SIZE,
    )?;
    let channels = mixer::allocate_channels(AUDIO_CHANNELS);
    if channels < AUDIO_CHANNELS {
        log::warn!("the mixer allocated {channels} of {AUDIO_CHANNELS} channels");
    }
    Ok(channels)
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("enabled", &self.open)
            .field("channels", &self.channels)
            .field("sounds", &self.sound_count())
            .finish_non_exhaustive()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        // The chunks go before the device: `Mix_FreeChunk` after
        // `Mix_CloseAudio` is undefined behaviour in `SDL2_mixer`.
        for slot in &mut self.sounds {
            *slot = None;
        }
        self.close_device();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // Pinning the guide values is the purpose of the test.
    #[allow(clippy::assertions_on_constants)]
    fn the_mixer_values_match_the_guide() {
        assert_eq!(AUDIO_CHANNELS, 32, "sistemas/04_AUDIO.md §2");
        assert_eq!(AUDIO_FREQUENCY, 44_100, "44100 Hz of the legacy audio.c");
        assert_eq!(AUDIO_OUTPUT_CHANNELS, 2, "stereo");
        assert_eq!(AUDIO_CHUNK_SIZE, 2048, "chunk size of the legacy audio.c");
        assert_eq!(MAX_SOUNDS, 64);
    }

    #[test]
    fn a_sound_id_round_trips_its_slot() {
        assert_eq!(SoundId::from_index(0).index(), 0);
        assert_eq!(SoundId::from_index(MAX_SOUNDS - 1).index(), 63);
    }
}
