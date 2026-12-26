// Copyright (c) 2026 OpenStrike Project
// settings.rs is part of OpenStrike.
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

//! Persistent settings of task `11`: video, audio, mouse, keyboard,
//! crosshair and network configuration in `config/settings.cfg`.
//!
//! The file is a plain `key=value` text, parsed by this module without any
//! extra crate (`04_REFERENCIA_C99.md` §9). Every value is validated on load:
//! an unknown key, a malformed line, an out-of-range value or a file that is
//! not UTF-8 falls back to the documented default, so a corrupt file never
//! prevents the game from starting. Saving writes a temporary file next to
//! the target and renames it over the target, the atomic save the system
//! allows.
//!
//! The structure is `Copy` and holds only fixed buffers ([`FixedStr`]), so
//! the settings screen and the input path read the bindings without
//! allocating. File I/O happens only at start-up and at exit, never in the
//! game tick (`D-40`).

// The setters are not part of the `11` contract and the `const` answer differs
// between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;
use std::path::{Path, PathBuf};

use crate::fixed::FixedStr;

/// Default configuration path, relative to the working directory.
pub const SETTINGS_PATH: &str = "config/settings.cfg";

/// Version line of the format written by [`Settings::serialize`].
pub const SETTINGS_VERSION: u32 = 1;

/// Default window width in pixels.
pub const DEFAULT_WIDTH: u32 = 1280;

/// Default window height in pixels.
pub const DEFAULT_HEIGHT: u32 = 720;

/// Smallest accepted window width in pixels.
pub const MIN_WIDTH: u32 = 640;

/// Largest accepted window width in pixels.
pub const MAX_WIDTH: u32 = 3840;

/// Smallest accepted window height in pixels.
pub const MIN_HEIGHT: u32 = 480;

/// Largest accepted window height in pixels.
pub const MAX_HEIGHT: u32 = 2160;

/// Presets the settings screen cycles through, in pixels.
pub const RESOLUTIONS: [(u32, u32); 6] = [
    (800, 600),
    (1024, 768),
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
];

/// Default master volume (0..=100).
pub const DEFAULT_MASTER_VOLUME: u8 = 100;

/// Default effects volume (0..=100).
pub const DEFAULT_EFFECTS_VOLUME: u8 = 100;

/// Largest accepted volume value.
pub const MAX_VOLUME: u8 = 100;

/// Default mouse sensitivity in degrees per pixel (the old `SENSIBILIDAD`).
pub const DEFAULT_SENSITIVITY: f32 = 0.15;

/// Smallest accepted mouse sensitivity in degrees per pixel.
pub const MIN_SENSITIVITY: f32 = 0.01;

/// Largest accepted mouse sensitivity in degrees per pixel.
pub const MAX_SENSITIVITY: f32 = 1.0;

/// Default field of view of the world: degrees across a 4:3 screen, as in the
/// reference games. Wider screens see more to the sides.
pub const DEFAULT_FOV: u8 = 90;

/// Smallest accepted field of view of the world.
pub const MIN_FOV: u8 = 70;

/// Largest accepted field of view of the world.
pub const MAX_FOV: u8 = 110;

/// Default field of view of the first-person weapon, on the same 4:3 measure.
pub const DEFAULT_WEAPON_FOV: u8 = 54;

/// Smallest accepted field of view of the weapon.
pub const MIN_WEAPON_FOV: u8 = 54;

/// Largest accepted field of view of the weapon.
pub const MAX_WEAPON_FOV: u8 = 68;

/// Default crosshair size in pixels.
pub const DEFAULT_CROSSHAIR_SIZE: u8 = 4;

/// Smallest accepted crosshair size in pixels.
pub const MIN_CROSSHAIR_SIZE: u8 = 1;

/// Largest accepted crosshair size in pixels.
pub const MAX_CROSSHAIR_SIZE: u8 = 24;

/// Default crosshair colour, the green of the HUD (`0.25, 1.0, 0.35`).
pub const DEFAULT_CROSSHAIR_COLOR: [u8; 3] = [64, 255, 89];

/// Default network port (`27015`, the usual Source port).
pub const DEFAULT_PORT: u16 = 27_015;

/// Smallest accepted network port.
pub const MIN_PORT: u16 = 1024;

/// Default player name.
pub const DEFAULT_PLAYER_NAME: &str = "Player";

/// Capacity of the player name in bytes.
pub const PLAYER_NAME_MAX: usize = 24;

/// Capacity of the last IP in bytes.
pub const LAST_IP_MAX: usize = 64;

/// Canonical key names shared by Windows and Linux.
///
/// The names are the game's own strings, not SDL's platform names, so a
/// `settings.cfg` written on one system binds the same key on the other
/// (`11` §12). `scripts` and the UI use the same [`Key::parse`] table.
pub const KEY_NAMES: [&str; 50] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Space",
    "LCtrl", "LShift", "LAlt", "Tab", "Enter", "Escape", "Up", "Down", "Left", "Right", "F1", "F2",
    "F3",
];

/// A keyboard key name from the stable [`KEY_NAMES`] table.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    name: FixedStr<12>,
}

impl Key {
    /// A key that is not bound to any name.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            name: FixedStr::new(),
        }
    }

    /// Parses a key name from the table, case-insensitively.
    ///
    /// Stores the canonical spelling, so the file and the screen always show
    /// the same string on every operating system. Returns `None` for a name
    /// outside [`KEY_NAMES`].
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        for canonical in KEY_NAMES {
            if canonical.eq_ignore_ascii_case(trimmed) {
                return Some(Self {
                    name: FixedStr::from_text(canonical),
                });
            }
        }
        None
    }

    /// Canonical name of the key, or `""` when it is not bound.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.name.as_str()
    }

    /// Whether the key holds a name.
    #[must_use]
    pub fn is_bound(&self) -> bool {
        !self.name.is_empty()
    }
}

impl Default for Key {
    fn default() -> Self {
        Self::none()
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// The main actions whose keys can be rebound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Walk forward.
    Forward,
    /// Walk back.
    Back,
    /// Strafe left.
    Left,
    /// Strafe right.
    Right,
    /// Jump.
    Jump,
    /// Crouch.
    Crouch,
    /// Walk slowly.
    Walk,
    /// Select the primary weapon slot.
    SlotPrimary,
    /// Select the secondary weapon slot.
    SlotSecondary,
    /// Select the knife slot.
    SlotKnife,
    /// Select the grenade slot.
    SlotGrenades,
    /// Select the C4 slot.
    SlotC4,
}

impl Action {
    /// Number of rebindable actions.
    pub const COUNT: usize = 12;

    /// Every action, in config order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Crouch,
        Self::Walk,
        Self::SlotPrimary,
        Self::SlotSecondary,
        Self::SlotKnife,
        Self::SlotGrenades,
        Self::SlotC4,
    ];

    /// Index of the action in [`Action::ALL`].
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Forward => 0,
            Self::Back => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Jump => 4,
            Self::Crouch => 5,
            Self::Walk => 6,
            Self::SlotPrimary => 7,
            Self::SlotSecondary => 8,
            Self::SlotKnife => 9,
            Self::SlotGrenades => 10,
            Self::SlotC4 => 11,
        }
    }

    /// Human label shown in the settings screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Forward => "Forward",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Jump => "Jump",
            Self::Crouch => "Crouch",
            Self::Walk => "Walk",
            Self::SlotPrimary => "Slot 1",
            Self::SlotSecondary => "Slot 2",
            Self::SlotKnife => "Slot 3",
            Self::SlotGrenades => "Slot 4",
            Self::SlotC4 => "Slot 5",
        }
    }

    /// `key=` name in `settings.cfg`.
    #[must_use]
    pub const fn config_key(self) -> &'static str {
        match self {
            Self::Forward => "key_forward",
            Self::Back => "key_back",
            Self::Left => "key_left",
            Self::Right => "key_right",
            Self::Jump => "key_jump",
            Self::Crouch => "key_crouch",
            Self::Walk => "key_walk",
            Self::SlotPrimary => "key_slot_primary",
            Self::SlotSecondary => "key_slot_secondary",
            Self::SlotKnife => "key_slot_knife",
            Self::SlotGrenades => "key_slot_grenades",
            Self::SlotC4 => "key_slot_c4",
        }
    }

    /// Default key name of the action, the bindings of `M-9`.
    #[must_use]
    pub const fn default_key(self) -> &'static str {
        match self {
            Self::Forward => "W",
            Self::Back => "S",
            Self::Left => "A",
            Self::Right => "D",
            Self::Jump => "Space",
            Self::Crouch => "LCtrl",
            Self::Walk => "LShift",
            Self::SlotPrimary => "1",
            Self::SlotSecondary => "2",
            Self::SlotKnife => "3",
            Self::SlotGrenades => "4",
            Self::SlotC4 => "5",
        }
    }

    /// Action of a `key=` name, or `None` for an unknown key.
    #[must_use]
    pub fn parse_config_key(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|action| action.config_key() == name)
    }
}

/// Shape of the crosshair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrosshairStyle {
    /// Four arms around the centre.
    Cross,
    /// A single dot.
    Dot,
    /// A diamond ring around the centre.
    Circle,
}

impl CrosshairStyle {
    /// Every style, in config order.
    pub const ALL: [Self; 3] = [Self::Cross, Self::Dot, Self::Circle];

    /// Label shown in the settings screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cross => "cross",
            Self::Dot => "dot",
            Self::Circle => "circle",
        }
    }

    /// Parses a style name; `None` for an unknown name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|style| style.label() == name)
    }
}

/// Persistent settings of the game (`11`).
// The structure mirrors the config sections one field each; a boolean flag per
// feature is the clearest representation of a settings file.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Window width in pixels.
    pub width: u32,
    /// Window height in pixels.
    pub height: u32,
    /// Fullscreen mode requested.
    pub fullscreen: bool,
    /// Vertical sync requested.
    pub vsync: bool,
    /// Field of view of the world, in degrees across a 4:3 screen.
    pub fov: u8,
    /// Field of view of the first-person weapon, on the same measure.
    pub weapon_fov: u8,
    /// Master volume 0..=100.
    pub master_volume: u8,
    /// Effects volume 0..=100.
    pub effects_volume: u8,
    /// Mouse sensitivity in degrees per pixel.
    pub sensitivity: f32,
    /// Invert the vertical mouse axis.
    pub invert_y: bool,
    /// Raw mouse input (relative motion without pointer acceleration).
    pub raw_input: bool,
    /// Key binding of every [`Action`], in [`Action::ALL`] order.
    pub keys: [Key; Action::COUNT],
    /// Crosshair size in pixels.
    pub crosshair_size: u8,
    /// Crosshair colour, red/green/blue bytes.
    pub crosshair_color: [u8; 3],
    /// Crosshair shape.
    pub crosshair_style: CrosshairStyle,
    /// Multiplayer player name.
    pub player_name: FixedStr<PLAYER_NAME_MAX>,
    /// Network port the host binds.
    pub port: u16,
    /// Last IP the player joined.
    pub last_ip: FixedStr<LAST_IP_MAX>,
}

impl Default for Settings {
    fn default() -> Self {
        let mut keys = [Key::none(); Action::COUNT];
        for action in Action::ALL {
            if let Some(key) = Key::parse(action.default_key()) {
                keys[action.index()] = key;
            }
        }
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            fullscreen: false,
            vsync: true,
            fov: DEFAULT_FOV,
            weapon_fov: DEFAULT_WEAPON_FOV,
            master_volume: DEFAULT_MASTER_VOLUME,
            effects_volume: DEFAULT_EFFECTS_VOLUME,
            sensitivity: DEFAULT_SENSITIVITY,
            invert_y: false,
            raw_input: true,
            keys,
            crosshair_size: DEFAULT_CROSSHAIR_SIZE,
            crosshair_color: DEFAULT_CROSSHAIR_COLOR,
            crosshair_style: CrosshairStyle::Cross,
            player_name: FixedStr::from_text(DEFAULT_PLAYER_NAME),
            port: DEFAULT_PORT,
            last_ip: FixedStr::new(),
        }
    }
}

impl Settings {
    /// Binding of `action`.
    #[inline]
    #[must_use]
    pub fn key(&self, action: Action) -> Key {
        self.keys[action.index()]
    }

    /// Replaces every field that is outside its valid range with its default.
    pub fn normalize(&mut self) {
        if self.width < MIN_WIDTH
            || self.width > MAX_WIDTH
            || self.height < MIN_HEIGHT
            || self.height > MAX_HEIGHT
        {
            self.width = DEFAULT_WIDTH;
            self.height = DEFAULT_HEIGHT;
        }
        if !(MIN_FOV..=MAX_FOV).contains(&self.fov) {
            self.fov = DEFAULT_FOV;
        }
        if !(MIN_WEAPON_FOV..=MAX_WEAPON_FOV).contains(&self.weapon_fov) {
            self.weapon_fov = DEFAULT_WEAPON_FOV;
        }
        if self.master_volume > MAX_VOLUME {
            self.master_volume = DEFAULT_MASTER_VOLUME;
        }
        if self.effects_volume > MAX_VOLUME {
            self.effects_volume = DEFAULT_EFFECTS_VOLUME;
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            self.sensitivity = DEFAULT_SENSITIVITY;
        }
        if self.crosshair_size < MIN_CROSSHAIR_SIZE || self.crosshair_size > MAX_CROSSHAIR_SIZE {
            self.crosshair_size = DEFAULT_CROSSHAIR_SIZE;
        }
        for (index, action) in Action::ALL.iter().enumerate() {
            let key = self.keys[index];
            let invalid = !key.is_bound()
                || Key::parse(key.as_str()).is_none()
                || self.keys[..index].contains(&key);
            if invalid {
                let fallback = Key::parse(action.default_key()).unwrap_or_default();
                // The defaults are unique, so the fallback cannot collide with
                // an earlier action; a file that swaps two defaults is repaired
                // in one pass.
                if self.keys[..index].contains(&fallback) {
                    self.keys[index] = Key::none();
                } else {
                    self.keys[index] = fallback;
                }
            }
        }
        let name = self.player_name.as_str();
        if name.is_empty() || name.len() > PLAYER_NAME_MAX || !name.chars().all(printable_ascii) {
            self.player_name = FixedStr::from_text(DEFAULT_PLAYER_NAME);
        }
        if self.port != 0 && self.port < MIN_PORT {
            self.port = DEFAULT_PORT;
        }
        let ip = self.last_ip.as_str();
        if !ip.is_empty() && ip.parse::<std::net::IpAddr>().is_err() {
            self.last_ip = FixedStr::new();
        }
    }

    /// This value after [`Settings::normalize`].
    #[must_use]
    pub fn validated(mut self) -> Self {
        self.normalize();
        self
    }

    /// Rebinds `action` to `key`.
    ///
    /// When another action already holds `key`, the two actions exchange their
    /// keys, so a rebind never leaves two actions on the same key.
    pub fn rebind(&mut self, action: Action, key: Key) {
        if !key.is_bound() || Key::parse(key.as_str()).is_none() {
            return;
        }
        let index = action.index();
        let previous = self.keys[index];
        if let Some(other) = self.keys.iter().position(|candidate| *candidate == key) {
            if other != index {
                self.keys[other] = previous;
            }
        }
        self.keys[index] = key;
    }

    /// Writes the `key=value` file into `out`.
    ///
    /// Called at shut-down or when the settings screen closes, never from the
    /// game loop; the caller owns the `String`.
    pub fn serialize(&self, out: &mut String) {
        use core::fmt::Write as _;
        let _ = writeln!(out, "version={SETTINGS_VERSION}");
        let _ = writeln!(out, "video_width={}", self.width);
        let _ = writeln!(out, "video_height={}", self.height);
        let _ = writeln!(out, "fullscreen={}", self.fullscreen);
        let _ = writeln!(out, "vsync={}", self.vsync);
        let _ = writeln!(out, "fov={}", self.fov);
        let _ = writeln!(out, "weapon_fov={}", self.weapon_fov);
        let _ = writeln!(out, "master_volume={}", self.master_volume);
        let _ = writeln!(out, "effects_volume={}", self.effects_volume);
        let _ = writeln!(out, "mouse_sensitivity={}", self.sensitivity);
        let _ = writeln!(out, "mouse_invert={}", self.invert_y);
        let _ = writeln!(out, "mouse_raw={}", self.raw_input);
        let _ = writeln!(out, "crosshair_size={}", self.crosshair_size);
        let _ = writeln!(
            out,
            "crosshair_color={},{},{}",
            self.crosshair_color[0], self.crosshair_color[1], self.crosshair_color[2]
        );
        let _ = writeln!(out, "crosshair_style={}", self.crosshair_style.label());
        for action in Action::ALL {
            let _ = writeln!(out, "{}={}", action.config_key(), self.key(action).as_str());
        }
        let _ = writeln!(out, "player_name={}", self.player_name.as_str());
        let _ = writeln!(out, "network_port={}", self.port);
        let _ = writeln!(out, "last_ip={}", self.last_ip.as_str());
    }

    /// Parses a `key=value` text.
    ///
    /// Unknown keys and malformed lines are ignored; an unknown format version
    /// returns the defaults. The result is always normalized.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut settings = Self::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            if key.eq_ignore_ascii_case("version") {
                match value.parse::<u32>() {
                    Ok(SETTINGS_VERSION) => {}
                    _ => return Self::default(),
                }
                continue;
            }
            settings.apply(key, value);
        }
        settings.normalize();
        settings
    }

    /// Parses arbitrary bytes; non-UTF-8 content returns the defaults.
    #[must_use]
    pub fn parse_bytes(data: &[u8]) -> Self {
        core::str::from_utf8(data).map_or_else(|_| Self::default(), Self::parse)
    }

    /// Applies one known `key=value` pair; invalid values keep the default.
    fn apply(&mut self, key: &str, value: &str) {
        match key {
            "video_width" => {
                if let Ok(parsed) = value.parse::<u32>() {
                    self.width = parsed;
                }
            }
            "video_height" => {
                if let Ok(parsed) = value.parse::<u32>() {
                    self.height = parsed;
                }
            }
            "fullscreen" => {
                if let Some(parsed) = parse_bool(value) {
                    self.fullscreen = parsed;
                }
            }
            "vsync" => {
                if let Some(parsed) = parse_bool(value) {
                    self.vsync = parsed;
                }
            }
            "fov" => {
                if let Ok(parsed) = value.parse::<u8>() {
                    self.fov = parsed;
                }
            }
            "weapon_fov" => {
                if let Ok(parsed) = value.parse::<u8>() {
                    self.weapon_fov = parsed;
                }
            }
            "master_volume" => {
                if let Ok(parsed) = value.parse::<u8>() {
                    self.master_volume = parsed;
                }
            }
            "effects_volume" => {
                if let Ok(parsed) = value.parse::<u8>() {
                    self.effects_volume = parsed;
                }
            }
            "mouse_sensitivity" => {
                if let Ok(parsed) = value.parse::<f32>() {
                    self.sensitivity = parsed;
                }
            }
            "mouse_invert" => {
                if let Some(parsed) = parse_bool(value) {
                    self.invert_y = parsed;
                }
            }
            "mouse_raw" => {
                if let Some(parsed) = parse_bool(value) {
                    self.raw_input = parsed;
                }
            }
            "crosshair_size" => {
                if let Ok(parsed) = value.parse::<u8>() {
                    self.crosshair_size = parsed;
                }
            }
            "crosshair_color" => {
                let mut parts = value.split(',');
                let (Some(r), Some(g), Some(b), None) = (
                    parts.next().and_then(|part| part.trim().parse::<u8>().ok()),
                    parts.next().and_then(|part| part.trim().parse::<u8>().ok()),
                    parts.next().and_then(|part| part.trim().parse::<u8>().ok()),
                    parts.next(),
                ) else {
                    return;
                };
                self.crosshair_color = [r, g, b];
            }
            "crosshair_style" => {
                if let Some(parsed) = CrosshairStyle::parse(value) {
                    self.crosshair_style = parsed;
                }
            }
            "player_name" => {
                if !value.is_empty() {
                    self.player_name = FixedStr::from_text(value);
                }
            }
            "network_port" => {
                if let Ok(parsed) = value.parse::<u16>() {
                    self.port = parsed;
                }
            }
            "last_ip" => {
                self.last_ip = FixedStr::from_text(value);
            }
            other => {
                if let Some(action) = Action::parse_config_key(other) {
                    if let Some(parsed) = Key::parse(value) {
                        self.keys[action.index()] = parsed;
                    }
                }
            }
        }
    }

    /// Reads `path`, returning the defaults when the file is missing or
    /// corrupt.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).map_or_else(|_| Self::default(), |bytes| Self::parse_bytes(&bytes))
    }

    /// Saves the settings to `path` through a temporary file and a rename.
    ///
    /// Creates the parent folder (`config/`) when needed. Returns the I/O
    /// error instead of panicking; the caller logs it and keeps running.
    pub fn save(path: &Path, settings: &Self) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut text = String::new();
        settings.serialize(&mut text);
        let temporary = temporary_path(path);
        std::fs::write(&temporary, text.as_bytes())?;
        if let Err(error) = std::fs::rename(&temporary, path) {
            // Some systems refuse to rename over an existing file; removing the
            // old file first is the best those systems allow.
            let _ = std::fs::remove_file(path);
            if let Err(retry) = std::fs::rename(&temporary, path) {
                let _ = std::fs::remove_file(&temporary);
                return Err(retry);
            }
            let _ = error;
        }
        Ok(())
    }
}

/// Characters a player name may contain: visible ASCII and spaces.
fn printable_ascii(ch: char) -> bool {
    (' '..='~').contains(&ch)
}

/// Strict boolean: `true` or `false`, ignoring case.
fn parse_bool(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

/// Temporary sibling path used by [`Settings::save`].
fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_valid_and_serialize_then_parse_back() {
        let defaults = Settings::default();
        assert_eq!(defaults, defaults.validated());
        assert_eq!(defaults.key(Action::Forward).as_str(), "W");
        assert_eq!(defaults.key(Action::Jump).as_str(), "Space");
        assert_eq!(defaults.crosshair_style, CrosshairStyle::Cross);
        assert_eq!(defaults.player_name.as_str(), DEFAULT_PLAYER_NAME);
        assert_eq!(defaults.port, DEFAULT_PORT);
        let mut text = String::new();
        defaults.serialize(&mut text);
        assert_eq!(Settings::parse(&text), defaults);
    }

    #[test]
    fn the_fields_of_view_are_kept_inside_their_ranges() {
        let chosen = Settings::parse("fov=110\nweapon_fov=68\n");
        assert_eq!((chosen.fov, chosen.weapon_fov), (MAX_FOV, MAX_WEAPON_FOV));
        let broken = Settings::parse("fov=200\nweapon_fov=10\n");
        assert_eq!(
            (broken.fov, broken.weapon_fov),
            (DEFAULT_FOV, DEFAULT_WEAPON_FOV)
        );
    }

    #[test]
    fn key_names_are_case_insensitive_and_reject_unknown_ones() {
        assert_eq!(Key::parse("w"), Key::parse("W"));
        assert_eq!(Key::parse(" space "), Key::parse("Space"));
        assert!(Key::parse("SuperKey").is_none());
        assert!(!Key::none().is_bound());
    }
}
