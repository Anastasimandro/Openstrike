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

//! `11` acceptance tests: defaults, save/load round trip, validation of a
//! corrupt file, out-of-range correction, key rebinding and stable key names.

#![allow(clippy::float_cmp)] // the parser and serializer keep the exact values

use std::path::PathBuf;

use openstrike_core::settings::{
    Action, CrosshairStyle, Key, Settings, DEFAULT_CROSSHAIR_COLOR, DEFAULT_EFFECTS_VOLUME,
    DEFAULT_HEIGHT, DEFAULT_MASTER_VOLUME, DEFAULT_PLAYER_NAME, DEFAULT_PORT, DEFAULT_SENSITIVITY,
    DEFAULT_WIDTH, KEY_NAMES, MAX_SENSITIVITY, MIN_SENSITIVITY, RESOLUTIONS, SETTINGS_VERSION,
};

/// Unique temporary path of this test binary; removed at the end of the test.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "openstrike_settings_{}_{name}.cfg",
        std::process::id()
    ))
}

#[test]
fn defaults_match_the_documented_values() {
    let settings = Settings::default();
    assert_eq!(settings.width, DEFAULT_WIDTH);
    assert_eq!(settings.height, DEFAULT_HEIGHT);
    assert_eq!((settings.width, settings.height), (1280, 720));
    assert!(!settings.fullscreen);
    assert!(settings.vsync);
    assert_eq!(settings.master_volume, DEFAULT_MASTER_VOLUME);
    assert_eq!(settings.effects_volume, DEFAULT_EFFECTS_VOLUME);
    assert_eq!(settings.sensitivity, DEFAULT_SENSITIVITY);
    assert!(!settings.invert_y);
    assert!(settings.raw_input);
    assert_eq!(settings.crosshair_style, CrosshairStyle::Cross);
    assert_eq!(settings.crosshair_color, DEFAULT_CROSSHAIR_COLOR);
    assert_eq!(settings.player_name.as_str(), DEFAULT_PLAYER_NAME);
    assert_eq!(settings.port, DEFAULT_PORT);
    assert!(settings.last_ip.is_empty());
    assert_eq!(settings.validated(), settings, "the defaults are valid");
}

#[test]
fn a_full_file_round_trips_through_save_and_load() {
    let path = temp_path("roundtrip");
    let mut settings = Settings {
        width: 1024,
        height: 768,
        fullscreen: true,
        vsync: false,
        master_volume: 35,
        effects_volume: 80,
        sensitivity: 0.5,
        invert_y: true,
        raw_input: false,
        crosshair_size: 9,
        crosshair_color: [255, 10, 20],
        crosshair_style: CrosshairStyle::Dot,
        player_name: openstrike_core::fixed::FixedStr::from_text("Ada"),
        port: 27_016,
        last_ip: openstrike_core::fixed::FixedStr::from_text("192.168.1.20"),
        ..Settings::default()
    };
    settings.rebind(Action::Forward, Key::parse("Up").expect("Up is a key name"));

    Settings::save(&path, &settings).expect("save must succeed");
    let loaded = Settings::load(&path);
    assert_eq!(loaded, settings, "every field survives the restart");
    // The temporary file of the atomic save is gone.
    let mut temporary = path.as_os_str().to_os_string();
    temporary.push(".tmp");
    assert!(!std::path::Path::new(&temporary).exists());
    // Saving again replaces the existing file.
    Settings::save(&path, &loaded).expect("second save must replace the file");
    assert_eq!(Settings::load(&path), settings);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_missing_file_returns_the_defaults() {
    let path = temp_path("missing");
    let _ = std::fs::remove_file(&path);
    assert_eq!(Settings::load(&path), Settings::default());
}

#[test]
fn a_corrupt_file_does_not_break_the_parse() {
    // Garbage, binary bytes, missing separators and an unknown version.
    assert_eq!(Settings::parse("\u{feff}"), Settings::default());
    assert_eq!(
        Settings::parse_bytes(&[0xff, 0xfe, 0x00, 0x80]),
        Settings::default()
    );
    assert_eq!(
        Settings::parse("this is not a setting\n=broken\nkey_without_value\n"),
        Settings::default()
    );
    assert_eq!(
        Settings::parse("version=999\nvideo_width=800\n"),
        Settings::default(),
        "an unknown version falls back to the defaults"
    );
    // Unknown keys are ignored and the known ones still load.
    let parsed = Settings::parse("unknown_key=1\nmaster_volume=42\nfuture_flag=true\n");
    assert_eq!(parsed.master_volume, 42);
    assert_eq!(parsed.effects_volume, DEFAULT_EFFECTS_VOLUME);
}

#[test]
fn the_parser_never_panics_on_arbitrary_text() {
    let lines = [
        "video_width=",
        "video_width=-5",
        "video_width=99999999999999999999",
        "video_height=abc",
        "fullscreen=maybe",
        "master_volume=300",
        "effects_volume=-1",
        "mouse_sensitivity=NaN",
        "mouse_sensitivity=-4",
        "crosshair_color=1,2",
        "crosshair_color=1,2,3,4",
        "crosshair_color=300,2,3",
        "crosshair_style=triangle",
        "key_jump=NotAKey",
        "player_name=\u{1}\u{2}",
        "network_port=999999",
        "last_ip=not an ip",
        "=",
        "==",
        "   ",
        "# comment",
    ];
    for line in lines {
        let parsed = Settings::parse(line);
        assert_eq!(parsed, parsed.validated());
        assert_eq!(Settings::parse_bytes(line.as_bytes()), parsed);
    }
    // A long garbage line is handled like any other.
    let garbage = "x".repeat(10_000);
    let _ = Settings::parse(&garbage);
}

#[test]
fn out_of_range_values_are_corrected_to_defaults() {
    let text = "version=1\n\
        video_width=20000\n\
        video_height=100000\n\
        master_volume=200\n\
        effects_volume=250\n\
        mouse_sensitivity=50\n\
        crosshair_size=255\n\
        network_port=80\n\
        key_forward=Nope\n\
        player_name=\u{7f}\n";
    let parsed = Settings::parse(text);
    assert_eq!(parsed.width, DEFAULT_WIDTH);
    assert_eq!(parsed.height, DEFAULT_HEIGHT);
    assert_eq!(parsed.master_volume, DEFAULT_MASTER_VOLUME);
    assert_eq!(parsed.effects_volume, DEFAULT_EFFECTS_VOLUME);
    assert_eq!(parsed.sensitivity, DEFAULT_SENSITIVITY);
    assert_eq!(
        parsed.crosshair_size,
        openstrike_core::settings::DEFAULT_CROSSHAIR_SIZE
    );
    assert_eq!(parsed.port, DEFAULT_PORT);
    assert_eq!(parsed.key(Action::Forward).as_str(), "W");
    assert_eq!(parsed.player_name.as_str(), DEFAULT_PLAYER_NAME);
    // Sensitivity just outside the range is also corrected.
    for bad in [
        MIN_SENSITIVITY - 0.001,
        MAX_SENSITIVITY + 0.001,
        f32::INFINITY,
    ] {
        let settings = Settings {
            sensitivity: bad,
            ..Settings::default()
        };
        assert_eq!(settings.validated().sensitivity, DEFAULT_SENSITIVITY);
    }
    // A resolution inside the range is kept even when it is not a preset.
    let parsed = Settings::parse("video_width=1360\nvideo_height=768\n");
    assert_eq!((parsed.width, parsed.height), (1360, 768));
}

#[test]
fn rebinding_works_for_every_main_action_and_swaps_duplicates() {
    let mut settings = Settings::default();
    // Every action is rebindable to a free key.
    for action in Action::ALL {
        let key = Key::parse("F1").expect("F1 is a key name");
        settings.rebind(action, key);
        assert_eq!(settings.key(action), key);
        // Put the action back on its default before the next one.
        let default = Key::parse(action.default_key()).expect("default key is valid");
        settings.rebind(action, default);
        assert_eq!(settings.key(action), default);
    }
    // Rebinding Forward to S (already used by Back) exchanges the two keys.
    let forward = settings.key(Action::Forward);
    let back = settings.key(Action::Back);
    settings.rebind(Action::Forward, back);
    assert_eq!(settings.key(Action::Forward), back);
    assert_eq!(settings.key(Action::Back), forward);
    // Every action still holds one unique key.
    for (index, action) in Action::ALL.iter().enumerate() {
        let key = settings.key(*action);
        assert!(key.is_bound());
        assert!(!settings.keys[..index].contains(&key));
    }
    // An unknown key is refused and changes nothing.
    let before = settings;
    settings.rebind(Action::Jump, Key::none());
    assert_eq!(settings, before);
    // The rebound bindings survive a serialization round trip.
    let mut text = String::new();
    settings.serialize(&mut text);
    assert_eq!(Settings::parse(&text), settings);
}

#[test]
fn key_names_are_stable_and_every_action_has_a_distinct_default() {
    assert_eq!(KEY_NAMES.len(), 50);
    // Parsing a canonical name returns the same string: the names are the
    // same on Windows and Linux because they are the game's own table.
    for name in KEY_NAMES {
        let key = Key::parse(name).expect("every table name parses");
        assert_eq!(key.as_str(), name);
    }
    let defaults = Settings::default();
    let mut seen = [""; Action::COUNT];
    for (index, action) in Action::ALL.iter().enumerate() {
        let literal = action.default_key();
        assert!(
            KEY_NAMES.contains(&literal),
            "{literal} is not in the key table"
        );
        let key = defaults.key(*action);
        assert_eq!(key.as_str(), literal);
        assert!(!seen.contains(&literal), "duplicate default {literal}");
        seen[index] = literal;
    }
    assert_eq!(RESOLUTIONS[2], (DEFAULT_WIDTH, DEFAULT_HEIGHT));
    assert_eq!(SETTINGS_VERSION, 1);
}

#[test]
fn the_settings_text_never_holds_a_session_token() {
    let mut text = String::new();
    Settings::default().serialize(&mut text);
    let lower = text.to_lowercase();
    assert!(!lower.contains("token"));
    assert!(!lower.contains("password"));
    assert!(!lower.contains("secret"));
}
