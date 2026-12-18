// Copyright (c) 2026 OpenStrike Project
// reconcile.rs is part of OpenStrike.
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

//! Reconciliation of task `13c-3` (`multiplayer/04_SNAPSHOTS_PREDICCION.md`
//! §6): threshold, re-simulation, snap, discard, counters, `u32` wrap, zero
//! allocations and a host/client pair with injected loss and reordering.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::net::predict::{phys_input_from_cmd, Prediction};
use openstrike_core::net::protocol::{
    InputCmd, SNAPSHOT_FLAG_CROUCHED, SNAPSHOT_FLAG_ON_GROUND, SNAPSHOT_FLAG_WALKING,
    SNAPSHOT_MAX_LEN,
};
use openstrike_core::net::reconcile::{
    ReconcileAction, ReconcileOutcome, Reconciler, RECONCILE_THRESHOLD,
};
use openstrike_core::net::snapshot::{
    build_snapshot, PlayerState, Snapshot, SnapshotHeader, SnapshotHistory, SnapshotPhase,
};
use openstrike_core::physics::{Broadphase, PhysPlayer};
use openstrike_core::types::TICK_DT;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

/// The local client uses slot 1 (slot 0 is the host).
const LOCAL_SLOT: u8 = 1;

/// The test room, embedded at compile time.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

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

/// Snapshot header for one local player.
fn host_header(server_tick: u32, last_input_tick: u32) -> SnapshotHeader {
    SnapshotHeader {
        num_players: 1,
        round: 1,
        server_tick,
        phase: SnapshotPhase::Active,
        score_ct: 0,
        score_t: 0,
        last_input_tick,
    }
}

/// Serializes a player state as the 31 B snapshot entry of `id`.
fn player_state(id: u8, player: &PhysPlayer) -> PlayerState {
    let mut flags = 0_u8;
    if player.crouched {
        flags |= SNAPSHOT_FLAG_CROUCHED;
    }
    if player.on_ground {
        flags |= SNAPSHOT_FLAG_ON_GROUND;
    }
    if player.walking {
        flags |= SNAPSHOT_FLAG_WALKING;
    }
    PlayerState {
        id,
        pos: player.pos,
        vel: player.vel,
        yaw: 0,
        pitch: 0,
        hp: 100,
        flags,
    }
}

/// The local player's entry of a decoded snapshot.
fn local_of(snapshot: &Snapshot) -> PlayerState {
    for index in 0..usize::from(snapshot.header.num_players) {
        if let Some(state) = snapshot.player(index) {
            if state.id == LOCAL_SLOT {
                return *state;
            }
        }
    }
    panic!("the snapshot must contain the local slot");
}

/// The host side of the simulated pair: physics tick plus 128-tick history.
struct HostSim {
    player: PhysPlayer,
    history: SnapshotHistory,
    jump_held: bool,
}

impl HostSim {
    fn new(world: &World) -> Self {
        Self {
            player: spawn_player(world),
            history: SnapshotHistory::new(),
            jump_held: false,
        }
    }

    fn step(&mut self, cmd: InputCmd, world: &World) {
        let input = phys_input_from_cmd(cmd, self.jump_held);
        self.jump_held = input.jump_held;
        self.player.tick(&input, &world.map, &world.grid, TICK_DT);
        assert!(self
            .history
            .record(LOCAL_SLOT, cmd.tick, self.player.pos, self.player.vel));
    }

    fn snapshot(&self, server_tick: u32, last_input_tick: u32) -> Snapshot {
        let state = player_state(LOCAL_SLOT, &self.player);
        let header = host_header(server_tick, last_input_tick);
        let snapshot = build_snapshot(header, &[state], &self.history, LOCAL_SLOT)
            .expect("build the snapshot");
        let mut bytes = [0_u8; SNAPSHOT_MAX_LEN];
        let written = snapshot.encode_into(&mut bytes).expect("encode snapshot");
        let decoded = Snapshot::decode(&bytes[..written]).expect("decode snapshot");
        assert_eq!(decoded, snapshot);
        decoded
    }
}

/// Delivers one snapshot as ENet channel 1 would: a snapshot older than the
/// last delivered `server_tick` is discarded by the transport and never reaches
/// the reconciler.
fn deliver_snapshot(
    client: &mut Reconciler,
    snapshot: Snapshot,
    world: &World,
    last_server_tick: &mut u32,
) -> Option<ReconcileOutcome> {
    if snapshot.header.server_tick <= *last_server_tick {
        return None;
    }
    *last_server_tick = snapshot.header.server_tick;
    let local = local_of(&snapshot);
    Some(client.reconcile(&snapshot.header, &local, &world.map, &world.grid))
}

/// An error below 1.0 u is a micro-error: it is ignored and moves nothing.
#[test]
fn error_below_one_unit_is_ignored_and_moves_nothing() {
    assert_eq!(RECONCILE_THRESHOLD, 1.0);
    let world = World::load();
    let mut host = HostSim::new(&world);
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=8_u32 {
        let cmd = command(tick, 0.0, -1.0, 0);
        client
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        host.step(cmd, &world);
    }
    let predicted = client.prediction().state_at(8).expect("tick 8 in the ring");
    let base = player_state(LOCAL_SLOT, &host.player);
    let before_pos = client.pos();
    let before_vel = client.vel();

    for delta in [0.5_f32, 0.999] {
        let nudged = PlayerState {
            pos: predicted.pos.add(Vec3::new(delta, 0.0, 0.0)),
            ..base
        };
        let outcome = client.reconcile(&host_header(8, 8), &nudged, &world.map, &world.grid);
        assert_eq!(outcome.action, ReconcileAction::Ignored);
        assert_eq!(outcome.replayed, 0);
        let error = outcome.error.expect("a measured error");
        assert!((error - delta).abs() < 1e-4, "error {error} vs {delta}");
        assert_eq!(client.pos().x.to_bits(), before_pos.x.to_bits());
        assert_eq!(client.pos().y.to_bits(), before_pos.y.to_bits());
        assert_eq!(client.pos().z.to_bits(), before_pos.z.to_bits());
        assert_eq!(client.vel().x.to_bits(), before_vel.x.to_bits());
        assert_eq!(client.vel().y.to_bits(), before_vel.y.to_bits());
        assert_eq!(client.vel().z.to_bits(), before_vel.z.to_bits());
        assert_eq!(outcome.player.pos, before_pos);
    }
    let counters = client.counters();
    assert_eq!(counters.ignored, 2);
    assert_eq!(counters.corrections, 0);
    assert_eq!(counters.snaps, 0);
    assert_eq!(counters.discarded, 0);
    assert_eq!(counters.errors, 2);
    assert!((counters.max_error - 0.999).abs() < 1e-4);
    assert!((counters.mean_error - 0.749_5).abs() < 1e-4);
}

/// An error at or above 1.0 u corrects to the host state at the checked tick.
#[test]
fn error_at_or_above_the_threshold_corrects() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=4_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    let predicted = client.prediction().state_at(4).expect("tick 4 in the ring");
    let host_state = PlayerState {
        pos: predicted.pos.add(Vec3::new(1.001, 0.0, 0.0)),
        vel: predicted.vel,
        ..player_state(LOCAL_SLOT, client.player())
    };
    let outcome = client.reconcile(&host_header(4, 4), &host_state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Corrected);
    assert_eq!(outcome.tick, 4);
    assert_eq!(outcome.replayed, 0, "the checkpoint is the current tick");
    let error = outcome.error.expect("a measured error");
    assert!(error >= 1.0);
    assert_eq!(client.pos().x.to_bits(), host_state.pos.x.to_bits());
    assert_eq!(client.pos().y.to_bits(), host_state.pos.y.to_bits());
    assert_eq!(client.pos().z.to_bits(), host_state.pos.z.to_bits());
    assert_eq!(client.vel().x.to_bits(), host_state.vel.x.to_bits());
    assert_eq!(client.vel().y.to_bits(), host_state.vel.y.to_bits());
    assert_eq!(client.vel().z.to_bits(), host_state.vel.z.to_bits());
    let counters = client.counters();
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.snaps, 0);
    assert_eq!(counters.ignored, 0);
    assert_eq!(counters.errors, 1);
    assert!((counters.max_error - error).abs() < 1e-6);
}

/// An error >= 1.0 u starts from the host checkpoint, re-simulates the stored
/// inputs up to the current tick and converges with the host.
#[test]
fn error_above_threshold_resimulates_and_converges() {
    let world = World::load();
    let mut host = HostSim::new(&world);
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=30_u32 {
        let cmd = command(tick, 0.0, -1.0, 0);
        client
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        host.step(cmd, &world);
        if tick == 24 {
            // Authoritative push the client did not predict.
            host.player.pos = host.player.pos.add(Vec3::new(6.0, 0.0, 0.0));
            assert!(host
                .history
                .record(LOCAL_SLOT, 24, host.player.pos, host.player.vel));
        }
    }
    let snapshot = host.snapshot(30, 24);
    let local = local_of(&snapshot);
    let predicted_at_checkpoint = client
        .prediction()
        .state_at(24)
        .expect("tick 24 in the ring");
    let expected_error = predicted_at_checkpoint.pos.sub(local.pos).length();
    assert!(expected_error >= 1.0, "error {expected_error}");

    let outcome = client.reconcile(&snapshot.header, &local, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Corrected);
    assert_eq!(outcome.tick, 24);
    assert_eq!(outcome.replayed, 6, "ticks 25..=30 are re-simulated");
    let error = outcome.error.expect("a measured error");
    assert!((error - expected_error).abs() < 1e-4);
    assert_eq!(client.pos().x.to_bits(), host.player.pos.x.to_bits());
    assert_eq!(client.pos().y.to_bits(), host.player.pos.y.to_bits());
    assert_eq!(client.pos().z.to_bits(), host.player.pos.z.to_bits());
    assert_eq!(client.vel().x.to_bits(), host.player.vel.x.to_bits());
    assert_eq!(client.vel().y.to_bits(), host.player.vel.y.to_bits());
    assert_eq!(client.vel().z.to_bits(), host.player.vel.z.to_bits());
    assert_eq!(outcome.player.pos, client.pos());
    assert_eq!(
        client.prediction().state_at(30).map(|entry| entry.pos),
        Some(host.player.pos)
    );

    // Both continue with the same inputs; the next snapshot is a micro-error.
    for tick in 31..=36_u32 {
        let cmd = command(tick, 0.0, -1.0, 0);
        client
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        host.step(cmd, &world);
    }
    let snapshot = host.snapshot(36, 36);
    let local = local_of(&snapshot);
    let outcome = client.reconcile(&snapshot.header, &local, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Ignored);
    assert!(outcome.error.expect("a measured error") < RECONCILE_THRESHOLD);
    assert_eq!(client.pos().x.to_bits(), host.player.pos.x.to_bits());
    assert_eq!(client.pos().y.to_bits(), host.player.pos.y.to_bits());
    assert_eq!(client.pos().z.to_bits(), host.player.pos.z.to_bits());
    let counters = client.counters();
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.snaps, 0);
    assert_eq!(counters.ignored, 1);
    assert_eq!(counters.errors, 2);
    assert!((counters.max_error - expected_error).abs() < 1e-4);
}

/// `lastInputTick == 0` does not reconcile and counts nothing.
#[test]
fn last_input_tick_zero_does_not_reconcile() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=5_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    let before_pos = client.pos();
    let before_vel = client.vel();
    let far_state = PlayerState {
        pos: before_pos.add(Vec3::new(50.0, 0.0, 0.0)),
        vel: Vec3::new(0.0, 0.0, 0.0),
        ..player_state(LOCAL_SLOT, client.player())
    };
    let outcome = client.reconcile(&host_header(10, 0), &far_state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Waiting);
    assert_eq!(outcome.tick, 0);
    assert_eq!(outcome.error, None);
    assert_eq!(outcome.replayed, 0);
    assert_eq!(client.pos(), before_pos);
    assert_eq!(client.vel(), before_vel);
    assert_eq!(outcome.player.pos, before_pos);
    let counters = client.counters();
    assert_eq!(
        counters,
        openstrike_core::net::reconcile::ReconcileCounters::default()
    );
}

/// A future `lastInputTick` or an invalid state is discarded.
#[test]
fn future_last_input_tick_and_invalid_state_are_discarded() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=5_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    let before_pos = client.pos();
    let state = player_state(LOCAL_SLOT, client.player());

    // Future relative to server_tick (6 > 5).
    let outcome = client.reconcile(&host_header(5, 6), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Discarded);
    assert_eq!(outcome.error, None);

    // Future relative to the last predicted tick (6 > 5), server_tick is later.
    let outcome = client.reconcile(&host_header(10, 6), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Discarded);
    assert_eq!(outcome.error, None);

    // NaN in the local state is discarded by PlayerState::validate.
    let mut invalid = state;
    invalid.pos.y = f32::NAN;
    let outcome = client.reconcile(&host_header(5, 4), &invalid, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Discarded);

    // num_players above 10 is discarded by SnapshotHeader::validate.
    let mut bad_header = host_header(5, 4);
    bad_header.num_players = 11;
    let outcome = client.reconcile(&bad_header, &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Discarded);

    assert_eq!(client.pos(), before_pos);
    assert_eq!(client.prediction().last_tick(), Some(5));
    let counters = client.counters();
    assert_eq!(counters.discarded, 4);
    assert_eq!(counters.corrections, 0);
    assert_eq!(counters.snaps, 0);
    assert_eq!(counters.ignored, 0);
    assert_eq!(counters.errors, 0);
}

/// Without history the state snaps to the host, places position and velocity
/// and clears the error without a panic.
#[test]
fn without_history_it_snaps_to_the_host_state() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 10..=14_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    let early = client
        .prediction()
        .state_at(11)
        .expect("tick 11 in the ring");
    let host_state = PlayerState {
        pos: early.pos.add(Vec3::new(20.0, 1.5, -4.0)),
        vel: Vec3::new(-30.0, 0.0, 15.0),
        flags: SNAPSHOT_FLAG_CROUCHED | SNAPSHOT_FLAG_ON_GROUND,
        ..player_state(LOCAL_SLOT, client.player())
    };

    // tick 9 was never predicted (the ring starts at 10) but is not future.
    let outcome = client.reconcile(&host_header(100, 9), &host_state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Snapped);
    assert_eq!(outcome.tick, 9);
    assert_eq!(outcome.error, None);
    assert_eq!(outcome.replayed, 0);
    assert_eq!(client.pos(), host_state.pos);
    assert_eq!(client.vel(), host_state.vel);
    assert!(client.player().on_ground);
    assert!(client.player().crouched);
    assert_eq!(client.prediction().last_tick(), None);
    let counters = client.counters();
    assert_eq!(counters.snaps, 1);
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.errors, 0);
    assert_eq!(counters.max_error, 0.0);
    assert_eq!(counters.mean_error, 0.0);
}

/// A tick older than the 128-entry ring is missing history and snaps too.
#[test]
fn overwritten_history_snaps_to_the_host_state() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=140_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    assert_eq!(client.prediction().state_at(1), None);
    let host_state = PlayerState {
        pos: Vec3::new(12.0, 3.0, -7.0),
        vel: Vec3::new(5.0, 0.0, 0.0),
        ..player_state(LOCAL_SLOT, client.player())
    };
    let outcome = client.reconcile(&host_header(140, 1), &host_state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Snapped);
    assert_eq!(outcome.error, None);
    assert_eq!(client.pos(), host_state.pos);
    assert_eq!(client.vel(), host_state.vel);
    let counters = client.counters();
    assert_eq!(counters.snaps, 1);
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.errors, 0);
}

/// A missing input in the re-simulation range makes the correction snap.
#[test]
fn missing_input_during_replay_snaps() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=5_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    // Skip ticks 6 and 7: tick 5 is in the ring, tick 8 is the current tick.
    client
        .predict(command(8, 0.0, -1.0, 0), &world.map, &world.grid)
        .expect("a newer tick is accepted");
    let checkpoint = client.prediction().state_at(5).expect("tick 5 in the ring");
    let host_state = PlayerState {
        pos: checkpoint.pos.add(Vec3::new(5.0, 0.0, 0.0)),
        vel: checkpoint.vel,
        ..player_state(LOCAL_SLOT, client.player())
    };
    let outcome = client.reconcile(&host_header(8, 5), &host_state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Snapped);
    assert_eq!(outcome.tick, 5);
    assert_eq!(outcome.replayed, 0);
    let error = outcome
        .error
        .expect("the error was measured before the replay");
    assert!((error - 5.0).abs() < 1e-4);
    assert_eq!(client.pos(), host_state.pos);
    assert_eq!(client.vel(), host_state.vel);
    let counters = client.counters();
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.snaps, 1);
    assert_eq!(counters.ignored, 0);
    assert_eq!(counters.errors, 1);
    assert!((counters.max_error - error).abs() < 1e-6);
    assert!((counters.mean_error - error).abs() < 1e-6);
}

/// Every counter matches the branches exercised in one sequence.
#[test]
fn counters_match_the_exercised_branches() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    for tick in 1..=4_u32 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command");
    }
    let predicted = client.prediction().state_at(4).expect("tick 4 in the ring");
    let base = PlayerState {
        vel: predicted.vel,
        ..player_state(LOCAL_SLOT, client.player())
    };

    // Two micro-errors: 0.25 u and 0.75 u.
    for delta in [0.25_f32, 0.75] {
        let state = PlayerState {
            pos: predicted.pos.add(Vec3::new(delta, 0.0, 0.0)),
            ..base
        };
        let outcome = client.reconcile(&host_header(4, 4), &state, &world.map, &world.grid);
        assert_eq!(outcome.action, ReconcileAction::Ignored);
    }
    // One correction with error 2.0 u (checkpoint at the current tick).
    let state = PlayerState {
        pos: predicted.pos.add(Vec3::new(2.0, 0.0, 0.0)),
        ..base
    };
    let outcome = client.reconcile(&host_header(4, 4), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Corrected);
    // No history: snap without an error sample.
    let state = PlayerState {
        pos: Vec3::new(12.0, 3.0, -7.0),
        ..base
    };
    let outcome = client.reconcile(&host_header(100, 50), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Snapped);
    assert_eq!(outcome.error, None);
    // A future lastInputTick is discarded.
    let outcome = client.reconcile(&host_header(10, 11), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Discarded);
    // lastInputTick == 0 waits.
    let outcome = client.reconcile(&host_header(10, 0), &state, &world.map, &world.grid);
    assert_eq!(outcome.action, ReconcileAction::Waiting);

    let counters = client.counters();
    assert_eq!(counters.ignored, 2);
    assert_eq!(counters.corrections, 2);
    assert_eq!(counters.snaps, 1);
    assert_eq!(counters.discarded, 1);
    assert_eq!(counters.errors, 3);
    assert!((counters.mean_error - 1.0).abs() < 1e-4);
    assert!((counters.max_error - 2.0).abs() < 1e-4);
}

/// Re-simulation works across the `u32` tick wrap.
#[test]
fn reconciliation_replays_across_the_u32_tick_wrap() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    let start = u32::MAX - 2;
    for offset in 0..6_u32 {
        let tick = start.wrapping_add(offset);
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("valid command across the wrap");
    }
    // Ticks: MAX-2, MAX-1, MAX, 0, 1, 2; checkpoint at MAX, current tick 2.
    assert_eq!(client.prediction().last_tick(), Some(2));
    let checkpoint = client
        .prediction()
        .state_at(u32::MAX)
        .expect("tick MAX in the ring");
    let host_state = PlayerState {
        pos: checkpoint.pos.add(Vec3::new(3.0, 0.0, 0.0)),
        vel: checkpoint.vel,
        ..player_state(LOCAL_SLOT, client.player())
    };
    let mut expected = *client.player();
    expected.pos = host_state.pos;
    expected.vel = host_state.vel;
    let mut jump_held = false;
    for tick in [0_u32, 1, 2] {
        let input = phys_input_from_cmd(command(tick, 0.0, -1.0, 0), jump_held);
        jump_held = input.jump_held;
        expected.tick(&input, &world.map, &world.grid, TICK_DT);
    }

    let outcome = client.reconcile(
        &host_header(2, u32::MAX),
        &host_state,
        &world.map,
        &world.grid,
    );
    assert_eq!(outcome.action, ReconcileAction::Corrected);
    assert_eq!(outcome.tick, u32::MAX);
    assert_eq!(outcome.replayed, 3, "ticks 0, 1 and 2");
    let error = outcome.error.expect("a measured error");
    assert!((error - 3.0).abs() < 1e-4);
    assert_eq!(client.pos().x.to_bits(), expected.pos.x.to_bits());
    assert_eq!(client.pos().y.to_bits(), expected.pos.y.to_bits());
    assert_eq!(client.pos().z.to_bits(), expected.pos.z.to_bits());
    assert_eq!(client.vel().x.to_bits(), expected.vel.x.to_bits());
    assert_eq!(client.vel().y.to_bits(), expected.vel.y.to_bits());
    assert_eq!(client.vel().z.to_bits(), expected.vel.z.to_bits());
    assert_eq!(client.prediction().last_tick(), Some(2));
    assert!(client.prediction().state_at(0).is_some());
    assert!(client.prediction().state_at(1).is_some());
    assert!(client.prediction().state_at(2).is_some());
}

/// A simulated host/client pair with injected loss and reordering converges.
#[test]
fn host_client_pair_with_loss_and_reordering_converges() {
    let world = World::load();
    let mut host = HostSim::new(&world);
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    let mut last_server_tick = 0_u32;
    let mut delivered = 0_u32;
    let mut dropped = 0_u32;
    let mut stale_reordered = 0_u32;
    let mut pending: Option<Snapshot> = None;

    for tick in 1..=96_u32 {
        let cmd = command(tick, 0.0, -1.0, 0);
        client
            .predict(cmd, &world.map, &world.grid)
            .expect("valid command");
        host.step(cmd, &world);
        if tick == 32 {
            // Authoritative push: the client only learns it from a snapshot.
            host.player.pos = host.player.pos.add(Vec3::new(4.0, 0.0, 0.0));
            assert!(host
                .history
                .record(LOCAL_SLOT, 32, host.player.pos, host.player.vel));
        }
        if !tick.is_multiple_of(4) {
            continue;
        }
        let snapshot = host.snapshot(tick, tick - 2);
        if tick == 36 {
            // Injected loss: the first snapshot after the push is dropped.
            dropped += 1;
            continue;
        }
        if tick == 60 {
            // Hold this snapshot; it arrives after the newer one at tick 64.
            pending = Some(snapshot);
            continue;
        }
        let outcome = deliver_snapshot(&mut client, snapshot, &world, &mut last_server_tick)
            .expect("a new snapshot is delivered");
        delivered += 1;
        if tick == 64 {
            let old = pending.take().expect("tick 60 was held");
            assert!(
                deliver_snapshot(&mut client, old, &world, &mut last_server_tick).is_none(),
                "ENet channel 1 discards the late old snapshot"
            );
            stale_reordered += 1;
        }
        if tick == 40 {
            assert_eq!(outcome.action, ReconcileAction::Corrected);
        }
    }
    assert_eq!(pending, None);
    assert_eq!(dropped, 1);
    assert_eq!(stale_reordered, 1);

    let final_snapshot = host.snapshot(97, 96);
    let outcome = deliver_snapshot(&mut client, final_snapshot, &world, &mut last_server_tick)
        .expect("the final snapshot is delivered");
    delivered += 1;
    assert_eq!(outcome.action, ReconcileAction::Ignored);
    assert_eq!(client.pos().x.to_bits(), host.player.pos.x.to_bits());
    assert_eq!(client.pos().y.to_bits(), host.player.pos.y.to_bits());
    assert_eq!(client.pos().z.to_bits(), host.player.pos.z.to_bits());
    assert_eq!(client.vel().x.to_bits(), host.player.vel.x.to_bits());
    assert_eq!(client.vel().y.to_bits(), host.player.vel.y.to_bits());
    assert_eq!(client.vel().z.to_bits(), host.player.vel.z.to_bits());

    let counters = client.counters();
    assert_eq!(counters.corrections, 1);
    assert_eq!(counters.snaps, 0);
    assert_eq!(counters.discarded, 0);
    assert!(counters.ignored >= 10);
    assert_eq!(counters.errors, counters.ignored + counters.corrections);
    assert!(
        counters.max_error >= 4.0,
        "max error {}",
        counters.max_error
    );
    assert!(counters.mean_error > 0.0);
    assert!(delivered >= 15);
}

/// Prediction, reconciliation (ignored, corrected and snap) allocate nothing.
#[test]
fn reconciliation_allocates_nothing() {
    let world = World::load();
    let mut client = Reconciler::new(Prediction::new(spawn_player(&world)));
    let mut tick = 1_u32;
    for _ in 0..4 {
        client
            .predict(command(tick, 0.0, -1.0, 0), &world.map, &world.grid)
            .expect("seed prediction");
        tick += 1;
    }
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            let cmd = command(tick, 0.0, -1.0, 0);
            let _ = client.predict(cmd, &world.map, &world.grid);
            let Some(current) = client.last_tick() else {
                tick = tick.wrapping_add(1);
                continue;
            };
            if step % 97 == 0 {
                // Tick older than the ring: snap without allocating.
                let older = current.wrapping_sub(500);
                let header = host_header(current, older);
                let state = player_state(LOCAL_SLOT, client.player());
                let _ = client.reconcile(&header, &state, &world.map, &world.grid);
            } else {
                let header = host_header(current, current);
                let mut state = player_state(LOCAL_SLOT, client.player());
                if step % 31 == 0 {
                    // Force a correction (step 31 etc.).
                    state.pos = state.pos.add(Vec3::new(5.0, 0.0, 0.0));
                }
                let _ = client.reconcile(&header, &state, &world.map, &world.grid);
            }
            tick = tick.wrapping_add(1);
        }
    });
    let counters = client.counters();
    assert!(counters.corrections > 0);
    assert!(counters.snaps > 0);
    assert!(counters.ignored > 0);
}
