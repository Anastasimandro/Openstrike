// Copyright (c) 2026 OpenStrike Project
// map_validation.rs is part of OpenStrike.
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

//! `map_validation`: every map asset must load, validate and be navigable.
//!
//! This is the automated part of `sistemas/03_MAPA_ZONAS_WAYPOINTS.md` §7: it
//! runs over each `assets/maps/*.json` on Linux and Windows CI. The assets are
//! embedded with `include_str!` so the test needs no working directory and can
//! run under Miri; a second test compares the embedded list against the real
//! directory so a new map cannot be forgotten.

use openstrike_core::map::waypoints::AStarWork;
use openstrike_core::map::Map;

/// Every map asset, embedded at compile time: add a row when a map is added.
const EMBEDDED_MAPS: &[(&str, &str)] = &[
    (
        "sala_prueba.json",
        include_str!("../../../assets/maps/sala_prueba.json"),
    ),
    (
        "menu_scene.json",
        include_str!("../../../assets/maps/menu_scene.json"),
    ),
];

#[test]
fn every_embedded_map_loads_validates_and_is_navigable() {
    assert!(!EMBEDDED_MAPS.is_empty(), "at least one map is required");

    for (name, json) in EMBEDDED_MAPS {
        let map = Map::from_json_bytes(json.as_bytes())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        map.validate()
            .unwrap_or_else(|error| panic!("{name}: {error}"));

        assert!(map.vertex_count > 0, "{name}: no geometry");
        assert!(
            usize::from(map.spawn_ct_count) > 0 && usize::from(map.spawn_t_count) > 0,
            "{name}: both teams need spawns"
        );
        assert!(
            map.bomb_site_a.is_some() && map.bomb_site_b.is_some(),
            "{name}: both bomb sites must be defined"
        );
        assert!(
            map.buy_zone_ct.is_some() && map.buy_zone_t.is_some(),
            "{name}: both buy zones must be defined"
        );
        assert!(!map.waypoints.is_empty(), "{name}: no waypoints");
        assert!(
            map.waypoints.is_symmetric(),
            "{name}: waypoint connections must be listed in both directions"
        );

        // A* reaches every node from every spawn, so bots can navigate.
        let mut work = AStarWork::new();
        let mut path = [0_u16; openstrike_core::map::MAP_MAX_WAYPOINTS];
        for spawn in 0..usize::from(map.spawn_ct_count) {
            let Some(start) = map.waypoints.nearest(map.spawn_ct(spawn)) else {
                panic!("{name}: spawn {spawn} has no nearest waypoint");
            };
            for goal in 0..map.waypoints.count() {
                assert!(
                    map.waypoints.find_path(&mut work, start, goal, &mut path) > 0,
                    "{name}: no path from spawn {spawn} (node {start}) to node {goal}"
                );
            }
        }
    }
}

// Miri has no filesystem isolation mode for `read_dir`, so the directory scan
// only runs on the Linux/Windows test jobs; the embedded maps above are always
// validated.
#[cfg(not(miri))]
#[test]
fn every_json_map_in_assets_is_embedded() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/maps");
    let entries = std::fs::read_dir(directory).expect("assets/maps must exist");

    let mut found = 0_usize;
    for entry in entries {
        let path = entry.expect("readable directory entry").path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        found += 1;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        assert!(
            EMBEDDED_MAPS.iter().any(|(embedded, _)| *embedded == name),
            "{name} exists in assets/maps but is not listed in EMBEDDED_MAPS"
        );
    }
    assert_eq!(
        found,
        EMBEDDED_MAPS.len(),
        "assets/maps and EMBEDDED_MAPS must list the same maps"
    );
}
