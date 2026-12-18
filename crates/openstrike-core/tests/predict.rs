// Copyright (c) 2026 OpenStrike Project
// predict.rs is part of OpenStrike.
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

//! Local prediction of task `13c-2` (`multiplayer/04_SNAPSHOTS_PREDICCION.md`
//! §5): 128-tick ring, `u32` wrap, determinism against a host-side tick, the
//! `H-19` hash and zero allocations.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::map::Map;
use openstrike_core::net::client_input::{ClientInput, LocalInput};
use openstrike_core::net::predict::{
    phys_input_from_cmd, Prediction, PredictionEntry, PredictionError, PREDICTION_HISTORY_LEN,
};
use openstrike_core::net::protocol::{
    InputCmd, InputError, INPUT_FLAG_CROUCH, INPUT_FLAG_FIRE, INPUT_FLAG_JUMP, INPUT_FLAG_RELOAD,
    INPUT_FLAG_RESERVED_MASK, INPUT_FLAG_USE, INPUT_FLAG_WALK, INPUT_PACKET_LEN,
};
use openstrike_core::physics::pmove::{PhysInput, PhysPlayer};
use openstrike_core::physics::Broadphase;
use openstrike_core::types::TICK_DT;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

/// One input period (33.334 ms) always crosses exactly one 30 Hz boundary.
const PERIOD_US: u64 = 33_334;

/// The test room, embedded at compile time.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// FNV-1a offset basis (64 bit), as in `recoil.rs`.
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;

/// The `H-19` hash of the 128-tick prediction; must match on Windows and Linux.
const H19_HASH: u64 = 0xAAC8_B3A8_9597_99F8;

/// A loaded map and the grid every tick goes through.
struct World {
    map: Box<Map>,
    grid: Broadphase,
}

impl World {
    fn load() -> Self {
        let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
        let grid = Broadphase::build(&map);
        Self { map, grid }
    }
}

/// A player standing on the floor at the first CT spawn.
fn spawn_player(world: &World) -> PhysPlayer {
    let mut player = PhysPlayer::at(world.map.spawn_ct(0));
    player.on_ground = true;
    player
}

/// A command with a world-space wish direction and no buttons.
fn command(tick: u32, wish_x: f32, wish_z: f32, flags: u8) -> InputCmd {
    InputCmd {
        tick,
        wish_x,
        wish_z,
        yaw: 0,
        pitch: 0,
        flags,
    }
}

/// FNV-1a of a 32-bit value, the accumulator of the `H-19` hash.
fn fnv1a(state: u64, value: u32) -> u64 {
    let mut hash = state;
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// The 128-tick prediction sequence: walking, strafing, a jump, a crouch, a
/// walk and an air strafe.
fn sequence(tick: u32) -> InputCmd {
    let slot = tick % 128;
    let (wish_x, wish_z, flags) = match slot {
        0..=31 => (0.0, -1.0, 0),
        32..=63 => (
            1.0,
            0.0,
            if slot.is_multiple_of(8) {
                INPUT_FLAG_JUMP
            } else {
                0
            },
        ),
        64..=95 => (0.6, -0.8, INPUT_FLAG_CROUCH | INPUT_FLAG_FIRE),
        96..=111 => (0.6, -0.8, INPUT_FLAG_WALK),
        _ => (-0.8, 0.6, 0),
    };
    command(tick, wish_x, wish_z, flags)
}

/// The `H-19` hash of the 128-tick prediction.
fn h19_hash(world: &World) -> u64 {
    let mut prediction = Prediction::new(spawn_player(world));
    let mut hash = FNV_OFFSET;
    for tick in 0..128_u32 {
        let entry = prediction
            .predict(sequence(tick), &world.map, &world.grid)
            .expect("valid command");
        hash = fnv1a(hash, entry.pos.x.to_bits());
        hash = fnv1a(hash, entry.pos.y.to_bits());
        hash = fnv1a(hash, entry.pos.z.to_bits());
        hash = fnv1a(hash, entry.vel.x.to_bits());
        hash = fnv1a(hash, entry.vel.y.to_bits());
        hash = fnv1a(hash, entry.vel.z.to_bits());
    }
    hash
}

/// The local player moves at once with no host, no snapshot and no wait, and
/// the render can read the current state after every tick.
#[test]
fn local_player_moves_without_waiting_for_the_host() {
    let world = World::load();
    let spawn = world.map.spawn_ct(0);
    let mut prediction = Prediction::new(spawn_player(&world));
    assert_eq!(prediction.pos(), spawn);

    for tick in 0..32_u32 {
        let entry = prediction
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
        assert_eq!(entry.pos, prediction.pos());
        assert_eq!(entry.vel, prediction.vel());
        assert_eq!(entry.input.tick, tick);
    }
    assert_eq!(prediction.last_tick(), Some(31));
    assert_eq!(prediction.len(), 32);
    assert!(
        prediction.pos().z < spawn.z - 20.0,
        "the player must have walked forward: {:?} -> {:?}",
        spawn,
        prediction.pos()
    );
    assert!(prediction.player().on_ground);
    assert_eq!(prediction.player().wall_overflows, 0);
}

/// The ring holds 128 ticks, overwrites the oldest and counts the overflow
/// without corrupting the stored entries.
#[test]
fn ring_keeps_128_ticks_and_overwrites_the_oldest() {
    assert_eq!(PREDICTION_HISTORY_LEN, 128);
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    for tick in 0..130_u32 {
        let entry = prediction
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
        assert_eq!(entry.tick, tick);
    }
    assert_eq!(prediction.len(), PREDICTION_HISTORY_LEN);
    assert_eq!(prediction.overwritten(), 2);
    // Ticks 0 and 1 were replaced by 128 and 129.
    assert_eq!(prediction.state_at(0), None);
    assert_eq!(prediction.state_at(1), None);
    assert_eq!(prediction.state_at(2).map(|e| e.tick), Some(2));
    assert_eq!(prediction.state_at(127).map(|e| e.tick), Some(127));
    assert_eq!(prediction.state_at(128).map(|e| e.tick), Some(128));
    assert_eq!(prediction.state_at(129).map(|e| e.tick), Some(129));
    assert_eq!(prediction.state_at(130), None);
    // Every stored entry carries the command it was predicted with.
    for tick in 2..130_u32 {
        let entry = prediction.state_at(tick).expect("in the ring");
        assert_eq!(entry.input, command(tick, 0.0, -1.0, 0));
        assert_eq!(prediction.input_at(tick), Some(entry.input));
    }
}

/// A lookup by tick returns the right entry or "does not exist"; gaps and
/// future ticks are `None`.
#[test]
fn state_at_returns_the_right_entry_or_none() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    assert_eq!(prediction.state_at(41), None);
    // The prediction starts at tick 40, so ticks below it never existed.
    for tick in 40..44_u32 {
        prediction
            .predict(sequence(tick), &world.map, &world.grid)
            .expect("valid command");
    }
    assert_eq!(prediction.state_at(39), None);
    assert_eq!(prediction.state_at(44), None);
    assert_eq!(prediction.state_at(1_000), None);
    let first = prediction.state_at(40).expect("first tick");
    let last = prediction.state_at(43).expect("last tick");
    assert_eq!(first.input, sequence(40));
    assert_eq!(last.input, sequence(43));
    assert_ne!(first.pos, last.pos);
    assert_eq!(prediction.input_at(42), Some(sequence(42)));
    assert_eq!(prediction.input_at(44), None);
}

/// The `u32` wrap neither breaks the lookup nor the ordering check.
#[test]
fn u32_wrap_keeps_lookup_and_order() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    let start = u32::MAX - 64;
    for offset in 0..130_u32 {
        let tick = start.wrapping_add(offset);
        prediction
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command across the wrap");
    }
    // 130 entries over a ring of 128: the first two ticks left the ring.
    assert_eq!(prediction.overwritten(), 2);
    assert_eq!(prediction.state_at(start), None);
    assert_eq!(prediction.state_at(start.wrapping_add(1)), None);
    for offset in 2..130_u32 {
        let tick = start.wrapping_add(offset);
        assert_eq!(
            prediction.state_at(tick).map(|e| e.tick),
            Some(tick),
            "tick {tick} around the u32 wrap"
        );
    }
    // u32::MAX and the ticks after it are in the ring.
    assert!(prediction.state_at(u32::MAX).is_some());
    assert!(prediction.state_at(0).is_some());
    let last = start.wrapping_add(129);
    assert_eq!(prediction.last_tick(), Some(last));
    assert_eq!(last, 64);

    // A duplicate or an older tick is refused across the wrap.
    assert_eq!(
        prediction.predict(command(last, 0.0, -1.0, 0), &world.map, &world.grid),
        Err(PredictionError::TickOrder)
    );
    assert_eq!(
        prediction.predict(command(u32::MAX, 0.0, -1.0, 0), &world.map, &world.grid),
        Err(PredictionError::TickOrder)
    );
    assert_eq!(prediction.rejected(), 2);
    // The next tick after the wrapped value is accepted again.
    let next = last.wrapping_add(1);
    assert_eq!(next, 65);
    assert!(prediction
        .predict(command(next, 0.0, -1.0, 0), &world.map, &world.grid)
        .is_ok());
    assert_eq!(prediction.last_tick(), Some(next));
}

/// A host-side `tick` run over the same inputs gives a bit-identical state
/// at every tick (the determinism that reconciliation depends on).
#[test]
fn host_tick_over_the_same_inputs_is_bit_identical() {
    let world = World::load();
    let start = spawn_player(&world);
    let mut prediction = Prediction::new(start);
    let mut host = start;
    let mut jump_held = false;
    for tick in 0..128_u32 {
        let cmd = sequence(tick);
        let entry = prediction
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        let physics: PhysInput = phys_input_from_cmd(cmd, jump_held);
        jump_held = physics.jump_held;
        host.tick(&physics, &world.map, &world.grid, TICK_DT);

        assert_eq!(entry.tick, tick);
        assert_eq!(entry.pos.x.to_bits(), host.pos.x.to_bits());
        assert_eq!(entry.pos.y.to_bits(), host.pos.y.to_bits());
        assert_eq!(entry.pos.z.to_bits(), host.pos.z.to_bits());
        assert_eq!(entry.vel.x.to_bits(), host.vel.x.to_bits());
        assert_eq!(entry.vel.y.to_bits(), host.vel.y.to_bits());
        assert_eq!(entry.vel.z.to_bits(), host.vel.z.to_bits());
        assert_eq!(prediction.pos().x.to_bits(), host.pos.x.to_bits());
        assert_eq!(prediction.pos().y.to_bits(), host.pos.y.to_bits());
        assert_eq!(prediction.pos().z.to_bits(), host.pos.z.to_bits());
        assert_eq!(prediction.vel().x.to_bits(), host.vel.x.to_bits());
        assert_eq!(prediction.vel().y.to_bits(), host.vel.y.to_bits());
        assert_eq!(prediction.vel().z.to_bits(), host.vel.z.to_bits());
        assert_eq!(prediction.player().on_ground, host.on_ground);
        assert_eq!(
            prediction.player().crouch_height.to_bits(),
            host.crouch_height.to_bits()
        );
    }
}

/// Invalid commands and out-of-order ticks are refused and counted without
/// changing the player or corrupting the ring.
#[test]
fn invalid_and_out_of_order_commands_leave_the_state_untouched() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    let before = prediction.player().pos;

    let mut nan = command(10, 0.0, -1.0, 0);
    nan.wish_x = f32::NAN;
    assert_eq!(
        prediction.predict(nan, &world.map, &world.grid),
        Err(PredictionError::Invalid(InputError::NonFinite))
    );
    let mut long = command(10, 0.8, 0.8, 0);
    long.tick = 10;
    assert_eq!(
        prediction.predict(long, &world.map, &world.grid),
        Err(PredictionError::Invalid(InputError::WishTooLong))
    );
    let reserved = command(10, 0.0, -1.0, INPUT_FLAG_RESERVED_MASK);
    assert_eq!(
        prediction.predict(reserved, &world.map, &world.grid),
        Err(PredictionError::Invalid(InputError::ReservedBits))
    );
    assert_eq!(prediction.rejected(), 3);
    assert!(prediction.is_empty());
    assert_eq!(prediction.last_tick(), None);
    assert_eq!(prediction.player().pos, before);

    let ok = prediction
        .predict(command(10, 0.0, -1.0, 0), &world.map, &world.grid)
        .expect("valid command");
    let after = prediction.player().pos;
    assert_ne!(after, before);
    assert_eq!(
        prediction.predict(command(10, 0.0, -1.0, 0), &world.map, &world.grid),
        Err(PredictionError::TickOrder)
    );
    assert_eq!(
        prediction.predict(command(9, 0.0, -1.0, 0), &world.map, &world.grid),
        Err(PredictionError::TickOrder)
    );
    assert_eq!(prediction.rejected(), 5);
    // The accepted tick is intact and the state did not move on the rejects.
    assert_eq!(prediction.state_at(10), Some(ok));
    assert_eq!(prediction.player().pos, after);
    assert_eq!(prediction.len(), 1);
    assert_eq!(prediction.overwritten(), 0);
}

/// Only movement is predicted: the fire, reload and use flags change nothing.
#[test]
fn fire_reload_and_use_flags_do_not_change_the_prediction() {
    let world = World::load();
    let mut plain = Prediction::new(spawn_player(&world));
    let mut buttons = Prediction::new(spawn_player(&world));
    for tick in 0..64_u32 {
        let base = sequence(tick);
        let fire = InputCmd {
            flags: base.flags | INPUT_FLAG_FIRE | INPUT_FLAG_RELOAD | INPUT_FLAG_USE,
            ..base
        };
        let left = plain
            .predict(base, &world.map, &world.grid)
            .expect("valid command");
        let right = buttons
            .predict(fire, &world.map, &world.grid)
            .expect("valid command");
        assert_eq!(left.pos, right.pos);
        assert_eq!(left.vel, right.vel);
    }
    assert_eq!(plain.pos(), buttons.pos());
    assert_eq!(plain.vel(), buttons.vel());
}

/// The jump flag is held state on the wire: it is one jump edge, not a jump
/// on every tick the key stays down.
#[test]
fn a_held_jump_flag_jumps_only_once() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    let mut takeoffs = 0_u32;
    let mut was_on_ground = true;
    for tick in 0..160_u32 {
        let entry = prediction
            .predict(
                command(tick, 0.0, -1.0, INPUT_FLAG_JUMP),
                &world.map,
                &world.grid,
            )
            .expect("valid command");
        let on_ground = prediction.player().on_ground;
        if was_on_ground && !on_ground {
            takeoffs += 1;
            assert_eq!(tick, 0, "the takeoff is the first tick only");
        }
        assert_eq!(entry.tick, tick);
        was_on_ground = on_ground;
    }
    assert_eq!(takeoffs, 1, "holding SPACE must not jump again on landing");
    assert!(
        prediction.player().on_ground,
        "the player must be back on the floor while SPACE is still held"
    );
}

/// The prediction consumes the exact `InputCmd` that `ClientInput` of `13c-1`
/// sends and stores in its own ring.
#[test]
fn client_input_commands_drive_the_prediction() {
    let world = World::load();
    let mut client = ClientInput::new();
    client.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let sample = LocalInput {
        wish_x: 0.0,
        wish_z: -1.0,
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        flags: 0,
    };
    let mut prediction = Prediction::new(spawn_player(&world));
    let mut sent = 0_u32;
    for tick in 0..64_u32 {
        assert_eq!(client.local_tick(), tick);
        let cmd = client
            .poll(PERIOD_US, sample, &mut wire)
            .expect("valid sample")
            .expect("one command per period");
        assert_eq!(cmd.tick, tick);
        let entry = prediction
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        assert_eq!(entry.input, cmd);
        assert_eq!(client.history_at(tick), Some(cmd));
        assert_eq!(prediction.input_at(tick), client.history_at(tick));
        client.advance_local_tick();
        sent += 1;
    }
    assert_eq!(sent, 64);
    assert_eq!(prediction.len(), 64);
    assert_eq!(client.history_len(), 64);
    assert!(prediction.pos().z < world.map.spawn_ct(0).z - 20.0);
}

/// A prediction tick, its lookup and its input copy allocate nothing.
#[test]
fn prediction_allocates_nothing() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    let mut current = 100_u32;
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            let cmd = sequence(step % 128);
            let cmd = InputCmd {
                tick: current,
                ..cmd
            };
            let _ = prediction.predict(cmd, &world.map, &world.grid);
            let _ = prediction.state_at(current);
            let _ = prediction.input_at(current);
            let _ = prediction.last_tick();
            let _ = prediction.pos();
            let _ = prediction.vel();
            let _ = prediction.player();
            let _ = prediction.len();
            let _ = prediction.overwritten();
            let _ = prediction.rejected();
            current = current.wrapping_add(1);
        }
    });
    assert_eq!(prediction.last_tick(), Some(current - 1));
    assert!(!prediction.is_empty());
}

/// `H-19`: the hash of the 128-tick prediction is the same on every target.
#[test]
fn the_128_tick_prediction_hashes_the_same_everywhere() {
    let world = World::load();
    assert_eq!(h19_hash(&world), H19_HASH);
}

/// A prediction entry keeps the exact bits of the tick that made it.
#[cfg(not(miri))]
#[test]
fn entry_bits_are_preserved_by_the_ring() {
    let world = World::load();
    let mut prediction = Prediction::new(spawn_player(&world));
    let mut last = PredictionEntry::default();
    for tick in 0..16_u32 {
        last = prediction
            .predict(sequence(tick), &world.map, &world.grid)
            .expect("valid command");
    }
    let stored = prediction.state_at(15).expect("in the ring");
    assert_eq!(stored, last);
    assert_eq!(stored.pos.x.to_bits(), last.pos.x.to_bits());
    assert_eq!(stored.vel.y.to_bits(), last.vel.y.to_bits());
}
