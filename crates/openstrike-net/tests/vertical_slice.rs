// Copyright (c) 2026 OpenStrike Project
// vertical_slice.rs is part of OpenStrike.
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

//! Headless loopback proof of the `13e-1` match loop over `127.0.0.1`.
//!
//! One process runs the host and the client runtimes through the real ENet
//! transport: connect, match hand-off, movement and jump, 30 Hz input, 20 Hz
//! snapshots, prediction and reconciliation, remote state, accepted and
//! rejected events, and an orderly disconnect. A second test proves that the
//! deterministic update steps allocate nothing under the counting allocator.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use std::net::SocketAddr;
use std::thread;
use std::time::{Duration, Instant};

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::{Bomb, RoundPhase, Team};
use openstrike_core::hud_state::HudState;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::net::client_input::LocalInput;
use openstrike_core::net::events::{Event, EventPayload, EventWindows};
use openstrike_core::net::input_queue::InputQueues;
use openstrike_core::net::protocol::{
    InputCmd, Token, INPUT_FLAG_CROUCH, INPUT_FLAG_JUMP, INPUT_PACKET_LEN,
};
use openstrike_core::net::reconcile::{Reconciler, RECONCILE_THRESHOLD};
use openstrike_core::net::remote::RemotePlayer;
use openstrike_core::net::session::SessionEventKind;
use openstrike_core::net::snapshot::{
    build_snapshot, PlayerState, SnapshotHeader, SnapshotHistory, SnapshotPhase,
};
use openstrike_core::net::validate::{HostView, PlayerView, Validator};
use openstrike_core::physics::{Broadphase, PhysPlayer};
use openstrike_core::weapons::inventory::Slot;
use openstrike_core::weapons::recoil::angles_of;
use openstrike_net::match_loop::{default_client_spawn, ClientMatch, HostMatch, TICK_US};
use openstrike_net::ClientState;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const TEST_TOKEN: &[u8; 16] = b"VERTICAL_SLICE_1";
const TEST_TOKEN_TEXT: &str = "VERTICAL_SLICE_1";
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");
const TIMEOUT: Duration = Duration::from_secs(5);

fn token() -> Token {
    Token::from_bytes(*TEST_TOKEN)
}

fn sample(wish_x: f32, wish_z: f32, jump: bool) -> LocalInput {
    let mut flags = 0_u8;
    if jump {
        flags |= INPUT_FLAG_JUMP;
    }
    LocalInput {
        wish_x,
        wish_z,
        yaw_degrees: 0.0,
        pitch_degrees: 0.0,
        flags,
    }
}

fn pump_until<F: FnMut(&mut HostMatch, &mut ClientMatch) -> bool>(
    host: &mut HostMatch,
    client: &mut ClientMatch,
    map: &Map,
    broadphase: &Broadphase,
    now: &mut u64,
    mut condition: F,
) {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        *now = now.saturating_add(16);
        host.service(*now, map).expect("host service");
        client
            .service(*now, map, broadphase)
            .expect("client service");
        if condition(host, client) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "condition timed out; host log: {:?}, client log: {:?}",
            host.log(),
            client.log()
        );
        thread::sleep(Duration::from_millis(1));
    }
}

fn run_tick(
    host: &mut HostMatch,
    client: &mut ClientMatch,
    map: &Map,
    broadphase: &Broadphase,
    now: &mut u64,
    input: LocalInput,
) {
    *now = now.saturating_add(16);
    host.service(*now, map).expect("host service");
    client
        .service(*now, map, broadphase)
        .expect("client service");
    host.tick(map, broadphase, *now, LocalInput::default());
    client.tick(map, broadphase, TICK_US, input);
    host.service(*now, map).expect("host service 2");
    client
        .service(*now, map, broadphase)
        .expect("client service 2");
}

#[test]
fn loopback_vertical_slice() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("test room");
    let broadphase = Broadphase::build(&map);

    let mut host = HostMatch::on_port(token(), 0, &map, "Host").expect("host");
    let port = host.local_addr().port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut client =
        ClientMatch::connect(token(), "Client", 0, addr, 0, default_client_spawn(&map))
            .expect("client connect");

    let mut now = 0_u64;

    // ---- connect: handshake accepted, both slots mirrored ----
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| matches!(c.state(), ClientState::Accepted { .. }) && h.player_count() == 2,
    );
    let slot = client.slot().expect("client slot");
    assert_eq!(slot, 1);
    assert_eq!(host.player_count(), 2);
    let mut joined = false;
    while let Some(event) = host.pop_announcement() {
        if event.kind == SessionEventKind::Joined && event.slot == 1 {
            joined = true;
        }
    }
    assert!(joined, "the host must announce the mirrored join");

    // ---- match ticks: movement, jump, 30 Hz input, 20 Hz snapshots ----
    let mut jumped = false;
    for tick in 0..96_u32 {
        let jump = (20..40).contains(&tick);
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(1.0, 0.0, jump),
        );
        let local = client.local_player();
        if local.pos.y > 2.0 {
            jumped = true;
        }
    }
    assert!(jumped, "the client must predict the jump");
    let moved_client = client.local_pos();
    assert!(moved_client.x > -120.0 + 5.0, "the client must move");
    let host_remote = host.player(1).expect("host remote slot");
    assert!(host_remote.pos.x > -120.0 + 5.0, "the host must move");

    // ---- walk into the east wall: physics collision unchanged ----
    for _ in 0..320_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(1.0, 0.0, false),
        );
    }
    let host_wall = host.player(1).expect("host remote slot").pos;
    assert!(
        host_wall.x < 256.0 - 8.0,
        "the host player crossed the east wall: {host_wall:?}"
    );
    assert!(
        client.local_pos().x < 256.0 - 8.0,
        "the client crossed the east wall: {:?}",
        client.local_pos()
    );

    // ---- settle stationary and compare prediction with authority ----
    for _ in 0..64_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let host_pos = host.player(1).expect("host remote slot").pos;
    let client_pos = client.local_pos();
    let error = host_pos.sub(client_pos).length();
    assert!(
        error < RECONCILE_THRESHOLD,
        "prediction differs from the host by {error} u (host {host_pos:?}, client {client_pos:?})"
    );

    // ---- frequencies and remote state ----
    assert!(
        client.snapshots_received() > 0,
        "the client must receive snapshots"
    );
    // 64 Hz ticks for the whole run; the 30 Hz input clock must be near half.
    let ticks_run = 96 + 320 + 64;
    let expected_inputs = (ticks_run * 30) / 64;
    let sent = client.input_sent_commands();
    assert!(
        sent.abs_diff(expected_inputs) <= 2,
        "sent {sent} inputs, expected about {expected_inputs}"
    );
    // 20 Hz snapshots over the ticks since the match started.
    assert!(
        client.snapshots_received() >= 100,
        "only {} snapshots received over {ticks_run} ticks",
        client.snapshots_received()
    );
    let remote_host = client
        .remote_snapshot(0)
        .expect("the client must record the host as a remote player");
    assert_eq!(remote_host.pos, host_pos_host(&host));
    let counters = client.reconcile_counters();
    assert!(
        counters.corrections >= 1 || counters.ignored >= 1,
        "reconciliation must have processed snapshots: {counters:?}"
    );

    // ---- accepted events: fire, reload, switch ----
    let before_fire = client.local_inventory().magazine();
    assert!(client.request_fire(), "fire request must be queued");
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| {
            h.inventory(1)
                .is_some_and(|inv| inv.magazine() + 1 == before_fire)
                && c.local_inventory().magazine() + 1 == before_fire
                && c.events_received() >= 1
        },
    );
    let host_mag = host.inventory(1).expect("host remote inventory").magazine();
    assert_eq!(host_mag, before_fire - 1);
    assert_eq!(client.local_inventory().magazine(), before_fire - 1);
    assert!(host
        .validation_counters(1)
        .is_some_and(|counters| counters.accepted >= 1));

    assert!(client.request_reload(), "reload request must be queued");
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| h.inventory(1).is_some_and(|inv| !inv.is_switching()) && c.events_received() >= 2,
    );
    for _ in 0..220_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let host_inv = host.inventory(1).expect("host remote inventory");
    let client_inv = client.local_inventory();
    assert_eq!(host_inv.magazine(), 30);
    assert_eq!(client_inv.magazine(), 30);
    assert_eq!(host_inv.reserve(), client_inv.reserve());

    assert!(
        client.request_switch(Slot::Secondary),
        "switch request must be queued"
    );
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| {
            h.inventory(1).and_then(|inv| inv.active_weapon()).is_some() && c.events_received() >= 3
        },
    );
    for _ in 0..50_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let host_inv = host.inventory(1).expect("host remote inventory");
    let client_inv = client.local_inventory();
    assert_eq!(host_inv.active_weapon(), client_inv.active_weapon());
    assert_eq!(host_inv.magazine(), client_inv.magazine());
    let mut host_hud = HudState::new();
    let mut client_hud = HudState::new();
    host.write_hud(1, &mut host_hud);
    client.write_local_hud(&mut client_hud);
    assert_eq!(host_hud.weapon.as_str(), client_hud.weapon.as_str());
    assert_eq!(host_hud.ammo_mag, client_hud.ammo_mag);
    assert_eq!(host_hud.ammo_reserve, client_hud.ammo_reserve);
    assert_eq!(host_hud.hp, client_hud.hp);
    assert_eq!(host_hud.hp, 100);

    // ---- rejected event: invalid slot, no partial effect, bounded reason ----
    let events_before = client.events_received();
    let host_accepts_before = host.validation_counters(1).map_or(0, |c| c.accepted);
    let host_inv_before = host.inventory(1).expect("host remote inventory");
    assert!(
        client.send_event(EventPayload::Switch { slot: 9 }),
        "invalid event must be queued for the host"
    );
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, _| {
            h.validation_counters(1)
                .is_some_and(|counters| counters.rejected >= 1)
        },
    );
    for _ in 0..8_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let counters = host.validation_counters(1).expect("validation counters");
    assert!(counters.rejected >= 1);
    assert_eq!(counters.accepted, host_accepts_before);
    assert_eq!(client.events_received(), events_before);
    let host_inv_after = host.inventory(1).expect("host remote inventory");
    assert_eq!(
        host_inv_after.active_weapon(),
        host_inv_before.active_weapon()
    );
    assert_eq!(host_inv_after.magazine(), host_inv_before.magazine());
    assert!(!host.reason_log().is_empty());
    assert!(host.reason_log().len() <= 64);
    assert!(
        host.reason_log()
            .entries()
            .iter()
            .any(|entry| entry.slot == 1 && entry.event == 3),
        "the reason log must record the rejected switch"
    );
    // ---- leave/disconnect: slot released, host keeps running ----
    client.disconnect(now).expect("client disconnect");
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| h.player_count() == 1 && matches!(c.state(), ClientState::Disconnected),
    );
    assert_eq!(host.player_count(), 1);
    assert!(host.player(1).is_none());
    let mut left = false;
    while let Some(event) = host.pop_announcement() {
        if event.kind == SessionEventKind::Left && event.slot == 1 {
            left = true;
        }
    }
    assert!(left, "the host must announce the leave");

    // ---- the token never appears in either connection log ----
    for index in 0..host.log().len() {
        if let Some(line) = host.log().line(index) {
            assert!(!line.contains(TEST_TOKEN_TEXT), "host log leaked the token");
        }
    }
    for index in 0..client.log().len() {
        if let Some(line) = client.log().line(index) {
            assert!(
                !line.contains(TEST_TOKEN_TEXT),
                "client log leaked the token"
            );
        }
    }
}

fn host_pos_host(host: &HostMatch) -> Vec3 {
    host.player(0).map_or(Vec3::ZERO, |player| player.pos)
}

/// Deterministic update steps allocate zero heap memory.
#[test]
fn deterministic_update_steps_allocate_nothing() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("test room");
    let broadphase = Broadphase::build(&map);
    let spawn = map.spawn_ct(0);

    let mut queues = InputQueues::new();
    let mut cmd = InputCmd {
        tick: 1,
        wish_x: 0.0,
        wish_z: -1.0,
        yaw: 0,
        pitch: 0,
        flags: INPUT_FLAG_CROUCH,
    };
    let mut packet = [0_u8; INPUT_PACKET_LEN];
    cmd.encode_packet_into(&mut packet).expect("encode input");

    let mut history = SnapshotHistory::new();
    let mut reconciler = Reconciler::at(spawn);
    let mut remote = RemotePlayer::new();
    let mut validator = Validator::new();
    let mut windows = EventWindows::new();
    let mut events_seen = 0_u16;

    let mut player = PhysPlayer::at(spawn);
    player.on_ground = true;
    let state = PlayerState {
        id: 1,
        pos: spawn,
        vel: Vec3::ZERO,
        yaw: 0,
        pitch: 0,
        hp: 100,
        flags: 0,
    };
    let header = SnapshotHeader {
        num_players: 1,
        round: 1,
        server_tick: 1,
        phase: SnapshotPhase::Active,
        score_ct: 0,
        score_t: 0,
        last_input_tick: 1,
    };
    let host_view = HostView::new(&map, RoundPhase::Active, 1, Bomb::new());
    let player_view = PlayerView::new(Team::Ct);

    // Warm the rings and reason log outside the counting closure.
    let warm_event = Event::new(100, 100, EventPayload::Reload);
    let mut warm_bytes = [0_u8; Event::MAX_SIZE];
    let warm_len = warm_event
        .encode_into(&mut warm_bytes)
        .expect("encode event");
    let _ = windows.receive_packet(1, &warm_bytes[..warm_len], 100);

    let mut state = state;
    assert_no_alloc(|| {
        for step in 0..32_u32 {
            let tick = 2 + step;
            cmd.tick = tick;
            let _ = queues.receive_packet(1, &packet, tick);
            let _ = queues.apply_tick(1, tick);
            let _ = reconciler.predict(cmd, &map, &broadphase);
            let _ = history.record(1, tick, player.pos, player.vel);
            state.pos = player.pos;
            let _ = build_snapshot(
                SnapshotHeader {
                    server_tick: tick,
                    last_input_tick: tick,
                    ..header
                },
                &[state],
                &history,
                1,
            );
            let _ = remote.record(tick, &state, u64::from(tick));
            let _ = remote.advance_time(u64::from(tick));
            let _ = remote.latest();
            events_seen = events_seen.wrapping_add(1);
            let event = Event::new(events_seen + 200, tick, EventPayload::Reload);
            let mut bytes = [0_u8; Event::MAX_SIZE];
            if event.encode_into(&mut bytes).is_ok() {
                let _ = windows.receive_event(1, event, tick);
                let _ = validator.validate_event(tick, 1, &event, &host_view, &player_view);
            }
        }
    });
    let _ = player;
}

// The host has been running for a while before the client joins, so the two
// tick clocks are far apart (the client starts its own at 1).
#[test]
fn late_joiner_can_still_fire() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("test room");
    let broadphase = Broadphase::build(&map);
    let mut host = HostMatch::on_port(token(), 0, &map, "Host").expect("host");
    let addr = SocketAddr::from(([127, 0, 0, 1], host.local_addr().port()));
    let mut now = 0_u64;
    for _ in 0..640_u32 {
        now += 16;
        host.tick(&map, &broadphase, now, LocalInput::default());
    }
    let mut client =
        ClientMatch::connect(token(), "Late", 0, addr, now, default_client_spawn(&map))
            .expect("client connect");
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| matches!(c.state(), ClientState::Accepted { .. }) && h.player_count() == 2,
    );
    for _ in 0..16_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let before = host.inventory(1).expect("inventory").magazine();
    assert!(client.request_fire(), "fire request must be queued");
    for _ in 0..32_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    assert_eq!(
        host.inventory(1).expect("inventory").magazine() + 1,
        before,
        "host dropped the shot: {:?}",
        host.event_counters(1)
    );
}

// A shot of the host has to take health from the client, and the client has to
// learn it from the snapshot.
#[test]
fn a_shot_hurts_the_other_player() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("test room");
    let broadphase = Broadphase::build(&map);
    let mut host = HostMatch::on_port(token(), 0, &map, "Host").expect("host");
    let addr = SocketAddr::from(([127, 0, 0, 1], host.local_addr().port()));
    let mut now = 0_u64;
    let mut client =
        ClientMatch::connect(token(), "Target", 0, addr, now, default_client_spawn(&map))
            .expect("client connect");
    pump_until(
        &mut host,
        &mut client,
        &map,
        &broadphase,
        &mut now,
        |h, c| matches!(c.state(), ClientState::Accepted { .. }) && h.player_count() == 2,
    );
    for _ in 0..64_u32 {
        run_tick(
            &mut host,
            &mut client,
            &map,
            &broadphase,
            &mut now,
            sample(0.0, 0.0, false),
        );
    }
    let from = host.local_player().expect("host player");
    let to = host.player(1).expect("client player");
    // From the eye down to the middle of the body.
    let mut towards = to.pos;
    towards.y += 36.0 - from.view_height();
    let (yaw, pitch) = angles_of(towards.sub(from.pos));
    let mut aim = sample(0.0, 0.0, false);
    aim.yaw_degrees = yaw;
    aim.pitch_degrees = pitch;
    for _ in 0..640_u32 {
        now += 16;
        host.service(now, &map).expect("host service");
        client
            .service(now, &map, &broadphase)
            .expect("client service");
        host.tick(&map, &broadphase, now, aim);
        let _ = host.local_fire(&map);
        client.tick(&map, &broadphase, 15_625, sample(0.0, 0.0, false));
        if client.local_health().hp() < 100 {
            break;
        }
    }
    assert!(
        client.local_health().hp() < 100,
        "from {:?} to {:?}, host sees hp {:?}, ammo {:?}",
        from.pos,
        to.pos,
        host.health(1).map(|h| h.hp()),
        host.local_inventory().map(|i| i.magazine()),
    );
    assert_eq!(
        host.take_local_hit(),
        Some(false),
        "the host must learn that it hit"
    );
    assert_eq!(host.take_local_hit(), None, "and only once");
}
