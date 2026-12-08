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
//! Positional sound (`6b`) lives here too: [`Audio::play_positioned`] records
//! the entity of the channel it got on the fixed `channel_entity[32]` table,
//! [`Audio::set_entity_position`] moves only the channels that table says are
//! active, and [`Audio::play_step`]/[`Audio::play_jump`] pick the sound of the
//! floor material with a default fallback. Interface and radio sounds go
//! through [`Audio::play`], which never positions anything. The angle and the
//! distance come from the `libm` helpers of `openstrike_core::math`, so this
//! module computes nothing with the platform maths library. The volume
//! settings (`11`) are still out of scope.

use core::fmt;
use std::path::Path;

use openstrike_core::math::{atan2_deg, cos_deg, sin_deg, Vec3};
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

/// Channels the per-channel entity table tracks (`channel_entity[32]`,
/// `sistemas/04_AUDIO.md` §3).
///
/// It is [`AUDIO_CHANNELS`] as a `usize`; the unit test
/// `the_channel_table_has_one_slot_per_mixer_channel` keeps the two equal.
pub const MAX_CHANNELS: usize = 32;

/// Distance value that `Mix_SetPosition` plays as silence
/// (`05_REFERENCIA_LIBS.md` §6).
pub const SILENT_DISTANCE: u8 = 255;

/// Highest audible distance in Hammer units (`05_REFERENCIA_LIBS.md` §6).
///
/// The mixer never sees world units: a sound at or beyond this distance is
/// positioned at [`SILENT_DISTANCE`].
pub const MAX_AUDIBLE_DISTANCE: f32 = 1500.0;

/// One full turn in degrees, the range the mixer's angle wraps at.
pub const ANGLE_FULL_TURN: f32 = 360.0;

/// Surface materials a step or a jump sound can be selected for
/// (`sistemas/04_AUDIO.md` §4: stone, metal, wood, sand).
pub const SURFACE_MATERIALS: usize = 4;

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

/// Identifier of the entity whose sound occupies a mixing channel.
///
/// The mixer only knows channel numbers, so [`Audio`] keeps the table
/// <code>channel_entity[[MAX_CHANNELS]]</code> that maps a channel back to the
/// entity that started the sound; that is what lets a moving entity be
/// repositioned without touching the channels of other sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(u16);

impl EntityId {
    /// Wraps a simulation entity number.
    #[must_use]
    pub const fn new(id: u16) -> Self {
        Self(id)
    }

    /// The simulation entity number.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// The two arguments of `Mix_SetPosition`.
///
/// `angle` is in degrees relative to the listener and normalised to
/// `0..360` (0 = front, 90 = right, 180 = behind, 270 = left); `distance` is
/// scaled to `0..=255`, where [`SILENT_DISTANCE`] is silence. Raw world units
/// never reach the mixer (`sistemas/04_AUDIO.md` §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Direction relative to the camera: 0 = front, 90 = right.
    pub angle: i16,
    /// Attenuation: 0 = on the listener, [`SILENT_DISTANCE`] = silence.
    pub distance: u8,
}

impl Position {
    /// A sound on top of the listener, straight ahead.
    pub const FRONT: Self = Self {
        angle: 0,
        distance: 0,
    };

    /// Whether the mixer plays this position as silence.
    ///
    /// [`SILENT_DISTANCE`] is the maximum of the `u8` the mixer takes, so the
    /// comparison is an equality.
    #[must_use]
    pub const fn is_silent(self) -> bool {
        self.distance == SILENT_DISTANCE
    }

    /// Position of `relative` (sound position minus listener position, in
    /// world space) for a listener whose camera yaw is `listener_yaw_deg`.
    ///
    /// The camera of `openstrike_core::math::Mat4::fps_view` looks at `-Z` at
    /// yaw 0 and turns right with a positive yaw, so `forward =
    /// (sin, 0, -cos)` and `right = (cos, 0, sin)`; the angle is
    /// `atan2(right, forward)`, which is the convention of
    /// `05_REFERENCIA_LIBS.md` §6. Only the horizontal offset is attenuated: a
    /// sound above the player is still on the same side.
    // FMA would round differently from the plain products of `core::math`
    // (`04_REFERENCIA_C99.md` §6); the audio field follows the same arithmetic.
    #[allow(clippy::suboptimal_flops)]
    #[must_use]
    pub fn from_relative(relative: Vec3, listener_yaw_deg: f32) -> Self {
        let yaw = if listener_yaw_deg.is_finite() {
            listener_yaw_deg
        } else {
            0.0
        };
        let sin = sin_deg(yaw);
        let cos = cos_deg(yaw);
        let forward = relative.x * sin - relative.z * cos;
        let right = relative.x * cos + relative.z * sin;
        let flat = Vec3::new(relative.x, 0.0, relative.z);
        Self {
            angle: angle_degrees(right, forward),
            distance: distance_value(flat.length()),
        }
    }
}

/// Angle of a camera-space offset, in degrees, normalised to `0..360`.
///
/// `right` is the offset along the camera's right vector and `forward` the one
/// along its forward vector, so 0 is straight ahead, 90 the right, 180 behind
/// and 270 the left (`sistemas/04_AUDIO.md` §3). A non-finite input counts as
/// straight ahead instead of producing a `NaN` angle.
#[inline]
#[must_use]
pub fn angle_degrees(right: f32, forward: f32) -> i16 {
    // Degrees in a full turn; `ANGLE_FULL_TURN` is the `f32` used by the
    // maths, this is the integer the mixer takes.
    const FULL_TURN_DEG: i16 = 360;
    if !right.is_finite() || !forward.is_finite() {
        return 0;
    }
    let degrees = atan2_deg(right, forward);
    let turned = if degrees < 0.0 {
        degrees + ANGLE_FULL_TURN
    } else {
        degrees
    };
    // `turned` is in `0..360` and the `+0.5` only rounds, so nothing truncates.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let rounded = (turned + 0.5) as i16;
    let angle = if rounded >= FULL_TURN_DEG {
        rounded - FULL_TURN_DEG
    } else {
        rounded
    };
    angle.clamp(0, FULL_TURN_DEG - 1)
}

/// `Mix_SetPosition` distance for a world distance in Hammer units.
///
/// The mixer's scale is `0..=255` with 255 as silence, so the world distance
/// is divided by [`MAX_AUDIBLE_DISTANCE`] and rounded; anything at or beyond
/// that distance — including an infinite one — is [`SILENT_DISTANCE`], while a
/// `NaN` or a negative distance counts as 0. A raw world unit never reaches
/// the mixer.
#[inline]
#[must_use]
pub fn distance_value(world_distance: f32) -> u8 {
    if world_distance.is_nan() || world_distance <= 0.0 {
        return 0;
    }
    let fraction = world_distance / MAX_AUDIBLE_DISTANCE;
    if fraction >= 1.0 {
        return SILENT_DISTANCE;
    }
    // The early return leaves `fraction * 255` in `0..255`, so this only
    // rounds; the value is positive, so no sign is lost. FMA would round
    // differently from the plain product of `core::math` (`04` §6).
    #[allow(
        clippy::suboptimal_flops,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let scaled = (fraction * f32::from(SILENT_DISTANCE) + 0.5) as u8;
    // 255 is reserved for the silence the cutoff above returns: a sound just
    // inside the cutoff stays audible.
    scaled.min(SILENT_DISTANCE - 1)
}

/// The mixer device plus the fixed table of loaded WAVs.
///
/// `Audio` holds no heap structure of its own: the table is an array and the
/// `Chunk` values it stores are owned by SDL. Dropping the value frees the
/// chunks and then closes the device, in that order, exactly once.
pub struct Audio {
    sounds: [Option<Chunk>; MAX_SOUNDS],
    /// Entity that started the sound of each mixing channel, if it is a
    /// positional one (`channel_entity[32]`).
    channel_entity: [Option<EntityId>; MAX_CHANNELS],
    /// Step and jump sounds per floor material, with a default fallback.
    surface: SurfaceSounds,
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
                    channel_entity: [None; MAX_CHANNELS],
                    surface: SurfaceSounds::new(),
                    channels,
                    open: true,
                }
            }
            Err(message) => {
                log::warn!("audio is disabled: {message}");
                Self {
                    sounds: empty_table(),
                    channel_entity: [None; MAX_CHANNELS],
                    surface: SurfaceSounds::new(),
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

    /// Plays `id` on `entity` and positions the channel it gets.
    ///
    /// The channel enters the entity table, so [`Audio::set_entity_position`]
    /// can move it later; `None` under the same conditions as [`Audio::play`]
    /// (disabled audio, an empty slot, every channel busy). Allocates nothing.
    #[must_use]
    pub fn play_positioned(
        &mut self,
        id: SoundId,
        entity: EntityId,
        position: Position,
    ) -> Option<i32> {
        let channel = self.play(id)?;
        if let Ok(index) = usize::try_from(channel) {
            if let Some(slot) = self.channel_entity.get_mut(index) {
                *slot = Some(entity);
            }
        }
        if let Err(message) = self.set_position(channel, position) {
            log::warn!("channel {channel} cannot be positioned: {message}");
        }
        Some(channel)
    }

    /// Plays the step sound of `material` for `entity` at `position`.
    ///
    /// A material without a sound falls back to the default step of
    /// [`Audio::surface_sounds`]; with neither, the call is silence and a
    /// debug line, never a crash (`sistemas/04_AUDIO.md` §4).
    #[must_use]
    pub fn play_step(
        &mut self,
        material: SurfaceMaterial,
        entity: EntityId,
        position: Position,
    ) -> Option<i32> {
        let sound = self.surface.step(material);
        self.play_surface(sound, "step", entity, position)
    }

    /// Plays the jump sound of `material` for `entity` at `position`.
    ///
    /// Same fallback as [`Audio::play_step`].
    #[must_use]
    pub fn play_jump(
        &mut self,
        material: SurfaceMaterial,
        entity: EntityId,
        position: Position,
    ) -> Option<i32> {
        let sound = self.surface.jump(material);
        self.play_surface(sound, "jump", entity, position)
    }

    /// Plays one surface sound, or nothing when the table has no sound for it.
    fn play_surface(
        &mut self,
        sound: Option<SoundId>,
        kind: &str,
        entity: EntityId,
        position: Position,
    ) -> Option<i32> {
        let Some(id) = sound else {
            log::debug!("no {kind} sound for this surface; using silence");
            return None;
        };
        self.play_positioned(id, entity, position)
    }

    /// Applies `Mix_SetPosition` to one channel.
    ///
    /// `Mix_SetPosition` reports failure with 0, the opposite of every other
    /// SDL call in the mixer; the `sdl2` wrapper already turns that into `Err`
    /// (`sistemas/04_AUDIO.md` §3). A disabled instance returns `Ok`, and a
    /// channel outside the mixer is an error instead of a panic.
    pub fn set_position(&self, channel: i32, position: Position) -> Result<(), String> {
        if !self.open {
            return Ok(());
        }
        if !(0..self.channels).contains(&channel) {
            // A programming error that the game loop cannot reach: the table
            // only ever holds channels the mixer handed back.
            return Err(String::from("the channel does not belong to the mixer"));
        }
        Channel(channel).set_position(position.angle, position.distance)
    }

    /// The entity that owns `channel`, if it plays a positional sound.
    #[must_use]
    pub fn channel_entity(&self, channel: i32) -> Option<EntityId> {
        usize::try_from(channel)
            .ok()
            .and_then(|index| self.channel_entity.get(index).copied().flatten())
    }

    /// Moves every active channel of `entity` to `position`.
    ///
    /// Returns how many channels were repositioned. A channel whose sound has
    /// already finished leaves the table, so a repeated call cannot keep
    /// positioning a slot the mixer handed to another sound.
    #[must_use]
    pub fn set_entity_position(&mut self, entity: EntityId, position: Position) -> usize {
        if !self.open {
            return 0;
        }
        // The channels are collected first: the table is borrowed mutably to
        // drop the slots that finished, and positioning borrows the instance.
        let mut active = [0_i32; MAX_CHANNELS];
        let mut count = 0;
        for (index, slot) in self.channel_entity.iter_mut().enumerate() {
            if *slot != Some(entity) {
                continue;
            }
            let Ok(channel) = i32::try_from(index) else {
                continue;
            };
            if !Channel(channel).is_playing() {
                *slot = None;
                continue;
            }
            active[count] = channel;
            count += 1;
        }
        let mut moved = 0;
        for channel in active.iter().take(count) {
            match self.set_position(*channel, position) {
                Ok(()) => moved += 1,
                Err(message) => log::warn!("channel {channel} cannot be positioned: {message}"),
            }
        }
        moved
    }

    /// Forgets the entity of `channel`; the mixer keeps playing the sound.
    pub fn release_channel(&mut self, channel: i32) {
        if let Ok(index) = usize::try_from(channel) {
            if let Some(slot) = self.channel_entity.get_mut(index) {
                *slot = None;
            }
        }
    }

    /// Stops every sound of `entity` and frees its channels.
    ///
    /// Returns how many channels were stopped.
    #[must_use]
    pub fn release_entity(&mut self, entity: EntityId) -> usize {
        let mut stopped = 0;
        for (index, slot) in self.channel_entity.iter_mut().enumerate() {
            if *slot != Some(entity) {
                continue;
            }
            *slot = None;
            if let Ok(channel) = i32::try_from(index) {
                Channel(channel).halt();
                stopped += 1;
            }
        }
        stopped
    }

    /// Channels that are currently playing a positional sound.
    #[must_use]
    pub fn positioned_channels(&self) -> usize {
        self.channel_entity.iter().flatten().count()
    }

    /// The per-material step and jump sounds.
    #[must_use]
    pub const fn surface_sounds(&self) -> &SurfaceSounds {
        &self.surface
    }

    /// The per-material step and jump sounds, to fill at load time.
    #[must_use]
    pub const fn surface_sounds_mut(&mut self) -> &mut SurfaceSounds {
        &mut self.surface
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

/// Floor material a step or a jump sound is selected for
/// (`sistemas/04_AUDIO.md` §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurfaceMaterial {
    /// Stone floors: the default of the test room.
    Stone,
    /// Metal walkways and grates.
    Metal,
    /// Wooden planks.
    Wood,
    /// Sand and dirt.
    Sand,
}

impl SurfaceMaterial {
    /// Every material, in table order.
    pub const ALL: [Self; SURFACE_MATERIALS] = [Self::Stone, Self::Metal, Self::Wood, Self::Sand];

    /// Slot of this material in the surface table.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Stone => 0,
            Self::Metal => 1,
            Self::Wood => 2,
            Self::Sand => 3,
        }
    }

    /// Material of a map face, from the texture name `M-4` already parses.
    ///
    /// The map format carries no material field, only the face texture name,
    /// so the four families of `sistemas/04_AUDIO.md` §4 are recognised by
    /// name; any other surface returns `None` and the caller falls back to the
    /// default sound. Case-insensitive, no allocation.
    #[must_use]
    pub fn from_material_name(name: &str) -> Option<Self> {
        if contains_ascii_case_insensitive(name, "metal")
            || contains_ascii_case_insensitive(name, "grate")
        {
            Some(Self::Metal)
        } else if contains_ascii_case_insensitive(name, "wood")
            || contains_ascii_case_insensitive(name, "plank")
        {
            Some(Self::Wood)
        } else if contains_ascii_case_insensitive(name, "sand")
            || contains_ascii_case_insensitive(name, "dirt")
        {
            Some(Self::Sand)
        } else if contains_ascii_case_insensitive(name, "stone")
            || contains_ascii_case_insensitive(name, "rock")
            || contains_ascii_case_insensitive(name, "concrete")
        {
            Some(Self::Stone)
        } else {
            None
        }
    }
}

/// Whether `haystack` contains `needle`, ignoring ASCII case, without
/// allocating.
fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

/// Step and jump sounds per floor material, with a default fallback.
///
/// Filled once at load time (`sistemas/04_AUDIO.md` §5), read from the tick
/// without allocating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSounds {
    steps: [Option<SoundId>; SURFACE_MATERIALS],
    jumps: [Option<SoundId>; SURFACE_MATERIALS],
    default_step: Option<SoundId>,
    default_jump: Option<SoundId>,
}

impl SurfaceSounds {
    /// An empty table: every surface is silence until a sound is set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            steps: [None; SURFACE_MATERIALS],
            jumps: [None; SURFACE_MATERIALS],
            default_step: None,
            default_jump: None,
        }
    }

    /// Sets the step sound of one material.
    pub const fn set_step(&mut self, material: SurfaceMaterial, sound: Option<SoundId>) {
        self.steps[material.index()] = sound;
    }

    /// Sets the jump sound of one material.
    pub const fn set_jump(&mut self, material: SurfaceMaterial, sound: Option<SoundId>) {
        self.jumps[material.index()] = sound;
    }

    /// Sets the step sound used by a material without one.
    pub const fn set_default_step(&mut self, sound: Option<SoundId>) {
        self.default_step = sound;
    }

    /// Sets the jump sound used by a material without one.
    pub const fn set_default_jump(&mut self, sound: Option<SoundId>) {
        self.default_jump = sound;
    }

    /// Step sound of `material`, or the default when it has none.
    #[must_use]
    pub fn step(&self, material: SurfaceMaterial) -> Option<SoundId> {
        self.steps[material.index()].or(self.default_step)
    }

    /// Jump sound of `material`, or the default when it has none.
    #[must_use]
    pub fn jump(&self, material: SurfaceMaterial) -> Option<SoundId> {
        self.jumps[material.index()].or(self.default_jump)
    }
}

impl Default for SurfaceSounds {
    fn default() -> Self {
        Self::new()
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

    // ---- `6b`: positional sound and surface sounds ----

    #[test]
    fn an_angle_uses_the_mixer_convention() {
        assert_eq!(angle_degrees(0.0, 1.0), 0, "straight ahead");
        assert_eq!(angle_degrees(1.0, 0.0), 90, "right");
        assert_eq!(angle_degrees(0.0, -1.0), 180, "behind");
        assert_eq!(angle_degrees(-1.0, 0.0), 270, "left");
        // A non-finite offset is straight ahead, never `NaN`.
        assert_eq!(angle_degrees(f32::NAN, 1.0), 0);
        assert_eq!(angle_degrees(1.0, f32::INFINITY), 0);
    }

    #[test]
    fn an_angle_wraps_at_the_full_turn() {
        // Just left of straight ahead is 359, just right of it is 1: the value
        // never leaves `0..360`, which is what `Mix_SetPosition` expects.
        assert_eq!(angle_degrees(-0.01, 1.0), 359);
        assert_eq!(angle_degrees(0.01, 1.0), 1);
        assert_eq!(
            angle_degrees(-1.0e-7, 1.0),
            0,
            "a rounding error stays at 0"
        );
    }

    #[test]
    // Degrees come from a range and are exact small integers.
    #[allow(clippy::cast_precision_loss)]
    fn every_direction_lands_inside_zero_to_three_sixty() {
        for degrees in 0..360_i32 {
            let radians = degrees as f32;
            let angle = angle_degrees(sin_deg(radians), cos_deg(radians));
            assert!((0..360).contains(&angle), "{degrees}° -> {angle}°");
            let difference = (i32::from(angle) - degrees).abs();
            assert!(
                difference.min(360 - difference) <= 1,
                "{degrees}° -> {angle}°"
            );
        }
    }

    #[test]
    fn the_distance_fades_to_silence() {
        assert_eq!(distance_value(0.0), 0);
        assert_eq!(distance_value(-10.0), 0);
        assert_eq!(distance_value(f32::NAN), 0);
        assert_eq!(distance_value(f32::INFINITY), SILENT_DISTANCE);
        let half = distance_value(MAX_AUDIBLE_DISTANCE * 0.5);
        assert!((126..=128).contains(&half), "half way is {half}");
        // Just inside the cutoff is still audible; the cutoff itself is not.
        assert!(distance_value(MAX_AUDIBLE_DISTANCE - 10.0) < SILENT_DISTANCE);
        assert_eq!(distance_value(MAX_AUDIBLE_DISTANCE), SILENT_DISTANCE);
        assert_eq!(distance_value(MAX_AUDIBLE_DISTANCE * 4.0), SILENT_DISTANCE);
        assert!(Position {
            angle: 0,
            distance: SILENT_DISTANCE
        }
        .is_silent());
    }

    #[test]
    fn a_sound_on_the_right_is_heard_on_the_right() {
        // Yaw 0 looks at -Z, so +X is the right and -Z the front.
        let right = Position::from_relative(Vec3::new(300.0, 0.0, 0.0), 0.0);
        assert_eq!(right.angle, 90);
        let left = Position::from_relative(Vec3::new(-300.0, 0.0, 0.0), 0.0);
        assert_eq!(left.angle, 270);
        let front = Position::from_relative(Vec3::new(0.0, 0.0, -300.0), 0.0);
        assert_eq!(front.angle, 0);
        // Behind is distinguishable from in front.
        let behind = Position::from_relative(Vec3::new(0.0, 0.0, 300.0), 0.0);
        assert_eq!(behind.angle, 180);
        assert_ne!(behind.angle, front.angle);
    }

    #[test]
    fn the_listener_yaw_rotates_the_field() {
        // Looking at +X (yaw 90°): +X is the front and +Z is the right.
        let front = Position::from_relative(Vec3::new(300.0, 0.0, 0.0), 90.0);
        assert_eq!(front.angle, 0);
        let right = Position::from_relative(Vec3::new(0.0, 0.0, 300.0), 90.0);
        assert_eq!(right.angle, 90);
        // A non-finite yaw behaves as yaw 0 instead of producing garbage.
        assert_eq!(
            Position::from_relative(Vec3::new(300.0, 0.0, 0.0), f32::NAN),
            Position::from_relative(Vec3::new(300.0, 0.0, 0.0), 0.0)
        );
    }

    #[test]
    fn the_distance_of_a_relative_offset_is_scaled() {
        assert_eq!(
            Position::from_relative(Vec3::new(0.0, 0.0, 0.0), 0.0),
            Position::FRONT
        );
        assert_eq!(
            Position::from_relative(Vec3::new(0.0, 0.0, -MAX_AUDIBLE_DISTANCE), 0.0).distance,
            SILENT_DISTANCE
        );
        // Height alone does not attenuate: the eye sits above the floor.
        assert_eq!(
            Position::from_relative(Vec3::new(0.0, 500.0, 0.0), 0.0).distance,
            0
        );
    }

    #[test]
    fn a_map_material_name_selects_the_surface() {
        assert_eq!(
            SurfaceMaterial::from_material_name("metal_grate"),
            Some(SurfaceMaterial::Metal)
        );
        assert_eq!(
            SurfaceMaterial::from_material_name("Wood_Planks"),
            Some(SurfaceMaterial::Wood)
        );
        assert_eq!(
            SurfaceMaterial::from_material_name("sand"),
            Some(SurfaceMaterial::Sand)
        );
        assert_eq!(
            SurfaceMaterial::from_material_name("concrete_stone"),
            Some(SurfaceMaterial::Stone)
        );
        // Anything else is the default sound.
        assert_eq!(SurfaceMaterial::from_material_name("floor"), None);
        assert_eq!(SurfaceMaterial::from_material_name(""), None);
    }

    #[test]
    fn a_surface_without_a_sound_falls_back_to_the_default() {
        let mut sounds = SurfaceSounds::new();
        assert_eq!(sounds.step(SurfaceMaterial::Stone), None);
        assert_eq!(sounds.jump(SurfaceMaterial::Stone), None);
        sounds.set_step(SurfaceMaterial::Metal, Some(SoundId::from_index(3)));
        sounds.set_default_step(Some(SoundId::from_index(7)));
        assert_eq!(
            sounds.step(SurfaceMaterial::Metal),
            Some(SoundId::from_index(3)),
            "the material wins over the default"
        );
        assert_eq!(
            sounds.step(SurfaceMaterial::Stone),
            Some(SoundId::from_index(7))
        );
        // The jump table is separate.
        assert_eq!(sounds.jump(SurfaceMaterial::Metal), None);
        sounds.set_jump(SurfaceMaterial::Metal, Some(SoundId::from_index(4)));
        assert_eq!(
            sounds.jump(SurfaceMaterial::Metal),
            Some(SoundId::from_index(4))
        );
        assert_eq!(sounds.jump(SurfaceMaterial::Sand), None);
        assert_eq!(SurfaceMaterial::ALL.len(), SURFACE_MATERIALS);
    }

    /// A disabled instance built without SDL: the disabled path reads the
    /// device state only, so no mixer function is ever called.
    fn disabled_audio() -> Audio {
        Audio {
            sounds: empty_table(),
            channel_entity: [None; MAX_CHANNELS],
            surface: SurfaceSounds::new(),
            channels: 0,
            open: false,
        }
    }

    #[test]
    fn a_disabled_instance_positions_nothing() {
        let mut audio = disabled_audio();
        assert!(!audio.is_enabled());
        assert_eq!(
            audio.play_positioned(SoundId::from_index(0), EntityId::new(1), Position::FRONT),
            None
        );
        assert_eq!(
            audio.play_step(SurfaceMaterial::Stone, EntityId::new(1), Position::FRONT),
            None
        );
        assert_eq!(
            audio.set_entity_position(
                EntityId::new(1),
                Position {
                    angle: 90,
                    distance: 10
                }
            ),
            0
        );
        assert_eq!(audio.positioned_channels(), 0);
        assert_eq!(audio.release_entity(EntityId::new(1)), 0);
        audio.release_channel(0);
        assert!(audio.set_position(0, Position::FRONT).is_ok());
        assert_eq!(audio.channel_entity(0), None);
    }

    #[test]
    fn the_channel_table_has_one_slot_per_mixer_channel() {
        assert_eq!(MAX_CHANNELS, 32);
        assert_eq!(usize::try_from(AUDIO_CHANNELS), Ok(MAX_CHANNELS));
        assert_eq!(EntityId::new(9).get(), 9);
    }
}
