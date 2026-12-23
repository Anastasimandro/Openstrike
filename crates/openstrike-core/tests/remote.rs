// Copyright (c) 2026 OpenStrike Project
// remote.rs is part of OpenStrike.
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

//! Remote state of task `14a` (`multiplayer/04_SNAPSHOTS_PREDICCION.md` §7):
//! 3-snapshot ring, tick-ordered insertion, duplicate/old discard, `pose_at`,
//! wrap-safe ticks, 500 ms freeze/unstable mark and zero allocations.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::math::Vec3;
use openstrike_core::net::protocol::{
    SNAPSHOT_FLAG_ON_GROUND, SNAPSHOT_FLAG_RESERVED_MASK, SNAPSHOT_FLAG_WALKING, SNAPSHOT_MAX_HP,
};
use openstrike_core::net::remote::{
    RemotePlayer, RemoteSnapshot, REMOTE_SNAPSHOT_CAPACITY, REMOTE_UNSTABLE_MS,
};
use openstrike_core::net::snapshot::PlayerState;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

/// A valid remote state with the given health and position.
fn state(hp: u8, x: f32, y: f32, z: f32) -> PlayerState {
    PlayerState {
        id: 2,
        pos: Vec3::new(x, y, z),
        vel: Vec3::new(8.0, 0.0, -16.0),
        yaw: 9_000,
        pitch: -4_500,
        hp,
        flags: SNAPSHOT_FLAG_ON_GROUND,
    }
}

/// Ticks of the stored snapshots in their stored (oldest to newest) order.
fn stored_ticks(remote: &RemotePlayer) -> Vec<u32> {
    remote
        .snapshots()
        .iter()
        .map(|snapshot| snapshot.server_tick)
        .collect()
}

/// Up to three snapshots are stored with every field of the state and the
/// latest pose is queryable without interpolation.
#[test]
fn stores_three_snapshots_and_queries_latest_pose() {
    assert_eq!(REMOTE_SNAPSHOT_CAPACITY, 3);
    assert_eq!(REMOTE_UNSTABLE_MS, 500);

    let mut remote = RemotePlayer::new();
    assert_eq!(remote.len(), 0);
    assert!(remote.is_empty());
    assert_eq!(remote.snapshots(), &[]);
    assert_eq!(remote.latest(), None);
    assert_eq!(remote.pose_at(0), None);
    assert_eq!(remote.last_data_ms(), None);

    let first = state(100, 10.0, 20.0, 30.0);
    let second = state(60, 40.0, 50.0, 60.0);
    let dead = state(0, 70.0, 80.0, 90.0);

    assert!(remote.record(100, &first, 1_000));
    assert_eq!(remote.len(), 1);
    assert!(!remote.is_empty());
    assert_eq!(remote.last_data_ms(), Some(1_000));
    assert_eq!(
        remote.latest(),
        Some(RemoteSnapshot {
            server_tick: 100,
            pos: first.pos,
            vel: first.vel,
            yaw: first.yaw,
            pitch: first.pitch,
            hp: first.hp,
            flags: first.flags,
            alive: true,
        })
    );

    assert!(remote.record(110, &second, 1_050));
    assert!(remote.record(120, &dead, 1_100));
    assert_eq!(remote.len(), 3);
    assert_eq!(stored_ticks(&remote), [100, 110, 120]);

    let latest = remote.latest().expect("the latest snapshot is stored");
    assert_eq!(latest.server_tick, 120);
    assert_eq!(latest.pos, dead.pos);
    assert_eq!(latest.hp, 0);
    assert!(!latest.alive);
    assert_eq!(remote.pose_at(120), Some(latest));
    assert_eq!(remote.pose_at(200), Some(latest));

    let middle = remote
        .pose_at(115)
        .expect("the middle snapshot governs 115");
    assert_eq!(middle.server_tick, 110);
    assert_eq!(middle.pos, second.pos);
    assert_eq!(middle.vel, second.vel);
    assert_eq!(middle.yaw, second.yaw);
    assert_eq!(middle.pitch, second.pitch);
    assert_eq!(middle.hp, 60);
    assert_eq!(middle.flags, SNAPSHOT_FLAG_ON_GROUND);
    assert!(middle.alive);

    assert_eq!(
        remote.pose_at(100).map(|snapshot| snapshot.server_tick),
        Some(100)
    );
    assert_eq!(
        remote.pose_at(99).map(|snapshot| snapshot.server_tick),
        Some(100)
    );
    assert_eq!(remote.pose_at(110), Some(middle));
    assert_eq!(remote.pose_at(111), Some(middle));
}

/// Duplicate ticks and snapshots older than the stored window are discarded;
/// a new snapshot overwrites the oldest entry and the capacity stays at 3.
#[test]
fn old_and_duplicate_snapshots_are_discarded() {
    let mut remote = RemotePlayer::new();
    let sample = state(100, 1.0, 2.0, 3.0);
    let moved = state(90, 4.0, 5.0, 6.0);

    assert!(remote.record(10, &sample, 100));
    assert!(!remote.record(10, &moved, 110));
    assert_eq!(stored_ticks(&remote), [10]);
    assert_eq!(remote.last_data_ms(), Some(100));

    assert!(!remote.record(9, &moved, 120));
    assert_eq!(stored_ticks(&remote), [10]);
    assert_eq!(remote.last_data_ms(), Some(100));

    assert!(remote.record(20, &sample, 130));
    assert!(!remote.record(10, &moved, 140));
    assert!(!remote.record(20, &moved, 140));
    assert!(remote.record(30, &sample, 150));
    assert_eq!(stored_ticks(&remote), [10, 20, 30]);

    assert!(remote.record(40, &moved, 160));
    assert_eq!(remote.len(), 3);
    assert_eq!(stored_ticks(&remote), [20, 30, 40]);
    assert_eq!(
        remote.latest().map(|snapshot| snapshot.pos),
        Some(moved.pos)
    );

    assert!(!remote.record(20, &sample, 170));
    assert!(!remote.record(19, &sample, 180));
    assert_eq!(stored_ticks(&remote), [20, 30, 40]);
    assert_eq!(remote.last_data_ms(), Some(160));

    // Out-of-order snapshots inside the stored window are inserted by tick.
    let mut reordered = RemotePlayer::new();
    assert!(reordered.record(100, &sample, 0));
    assert!(reordered.record(120, &moved, 50));
    assert!(reordered.record(110, &sample, 60));
    assert_eq!(stored_ticks(&reordered), [100, 110, 120]);
    assert_eq!(
        reordered.latest().map(|snapshot| snapshot.server_tick),
        Some(120)
    );
    assert_eq!(
        reordered.pose_at(110).map(|snapshot| snapshot.server_tick),
        Some(110)
    );

    // A fourth tick in the middle keeps the newest three.
    assert!(reordered.record(115, &moved, 70));
    assert_eq!(stored_ticks(&reordered), [110, 115, 120]);
    assert_eq!(reordered.len(), REMOTE_SNAPSHOT_CAPACITY);
}

/// The tick comparison handles the `u32` wrap in both insertion and queries.
#[test]
fn tick_wrap_is_ordered() {
    let mut remote = RemotePlayer::new();
    let sample = state(100, 1.0, 2.0, 3.0);
    let start = u32::MAX - 1;

    assert!(remote.record(start, &sample, 0));
    assert!(remote.record(start.wrapping_add(1), &sample, 50));
    assert!(remote.record(start.wrapping_add(2), &sample, 100));
    assert_eq!(stored_ticks(&remote), [u32::MAX - 1, u32::MAX, 0]);

    assert_eq!(
        remote
            .pose_at(u32::MAX)
            .map(|snapshot| snapshot.server_tick),
        Some(u32::MAX)
    );
    assert_eq!(
        remote.pose_at(0).map(|snapshot| snapshot.server_tick),
        Some(0)
    );
    assert_eq!(
        remote
            .pose_at(u32::MAX - 2)
            .map(|snapshot| snapshot.server_tick),
        Some(u32::MAX - 1)
    );
    assert_eq!(
        remote.pose_at(1).map(|snapshot| snapshot.server_tick),
        Some(0)
    );

    assert!(!remote.record(start.wrapping_sub(1), &sample, 120));
    assert!(!remote.record(0, &sample, 130));
    assert_eq!(stored_ticks(&remote), [u32::MAX - 1, u32::MAX, 0]);

    assert!(remote.record(start.wrapping_add(3), &sample, 150));
    assert_eq!(stored_ticks(&remote), [u32::MAX, 0, 1]);
    assert!(remote.record(start.wrapping_add(4), &sample, 200));
    assert_eq!(stored_ticks(&remote), [0, 1, 2]);
}

/// After 500 ms without data the player freezes on its last pose and is marked
/// unstable; a newer accepted snapshot clears the mark and resets the timer.
#[test]
fn stale_player_freezes_and_is_marked_unstable_after_500_ms() {
    let mut remote = RemotePlayer::new();
    let first = state(100, 1.0, 2.0, 3.0);
    let second = state(80, 4.0, 5.0, 6.0);

    // An empty player has no pose to freeze and is never marked unstable.
    assert!(!remote.advance_time(10_000));
    assert!(!remote.is_unstable());
    assert!(!remote.is_frozen());

    assert!(remote.record(100, &first, 1_000));
    assert!(!remote.advance_time(1_499));
    assert!(!remote.is_unstable());
    assert!(!remote.is_frozen());
    assert_eq!(
        remote.latest().map(|snapshot| snapshot.server_tick),
        Some(100)
    );

    assert!(remote.advance_time(1_500));
    assert!(remote.is_unstable());
    assert!(remote.is_frozen());
    assert_eq!(
        remote.latest().map(|snapshot| snapshot.server_tick),
        Some(100)
    );
    assert_eq!(
        remote.latest().map(|snapshot| snapshot.pos),
        Some(first.pos)
    );
    assert!(remote.advance_time(2_000));
    assert!(remote.is_unstable());

    // A discarded older snapshot neither clears the mark nor refreshes time.
    assert!(!remote.record(99, &second, 1_600));
    assert!(remote.is_unstable());
    assert_eq!(remote.last_data_ms(), Some(1_000));

    // A newer accepted snapshot clears freeze/unstable and restarts the timer.
    assert!(remote.record(101, &second, 1_600));
    assert!(!remote.is_unstable());
    assert!(!remote.is_frozen());
    assert_eq!(remote.last_data_ms(), Some(1_600));
    assert_eq!(
        remote.latest().map(|snapshot| snapshot.pos),
        Some(second.pos)
    );

    assert!(!remote.advance_time(2_099));
    assert!(!remote.is_unstable());
    assert!(remote.advance_time(2_100));
    assert!(remote.is_unstable());
    assert!(remote.is_frozen());
}

/// Invalid player states are discarded and do not count as data.
#[test]
fn invalid_state_is_discarded() {
    let mut remote = RemotePlayer::new();
    let valid = state(100, 1.0, 2.0, 3.0);

    let mut bad_slot = valid;
    bad_slot.id = 10;
    assert!(!remote.record(1, &bad_slot, 0));

    let mut bad_pos = valid;
    bad_pos.pos.x = f32::NAN;
    assert!(!remote.record(1, &bad_pos, 0));

    let mut bad_vel = valid;
    bad_vel.vel.z = f32::INFINITY;
    assert!(!remote.record(1, &bad_vel, 0));

    let mut bad_hp = valid;
    bad_hp.hp = SNAPSHOT_MAX_HP + 1;
    assert!(!remote.record(1, &bad_hp, 0));

    let mut bad_flags = valid;
    bad_flags.flags = SNAPSHOT_FLAG_WALKING | SNAPSHOT_FLAG_RESERVED_MASK;
    assert!(!remote.record(1, &bad_flags, 0));

    assert!(remote.is_empty());
    assert_eq!(remote.latest(), None);
    assert_eq!(remote.last_data_ms(), None);
    assert!(!remote.advance_time(10_000));
    assert!(!remote.is_unstable());
}

/// The loop path (record, time advance, queries and discards) never touches
/// the heap.
#[test]
fn remote_operations_do_not_allocate() {
    let states = [
        state(100, 0.0, 0.0, 0.0),
        state(60, 10.0, 0.0, -10.0),
        state(0, 20.0, 0.0, -20.0),
    ];

    assert_no_alloc(|| {
        let mut remote = RemotePlayer::new();
        let mut next_tick = u32::MAX - 1;
        let mut now_ms = 0_u64;
        for _ in 0..ALLOC_CYCLES {
            for sample in &states {
                now_ms = now_ms.wrapping_add(15);
                let tick = next_tick;
                assert!(remote.record(tick, sample, now_ms));
                let _ = remote.advance_time(now_ms);
                assert_eq!(
                    remote.pose_at(tick).map(|snapshot| snapshot.server_tick),
                    Some(tick)
                );
                let _ = remote.latest();
                let _ = remote.snapshots();
                let _ = remote.len();
                let _ = remote.is_empty();
                let _ = remote.is_unstable();
                let _ = remote.is_frozen();
                let _ = remote.last_data_ms();
                next_tick = next_tick.wrapping_add(1);
            }
            let _ = remote.record(next_tick.wrapping_sub(1), &states[0], now_ms);
            let _ = remote.record(next_tick.wrapping_sub(10), &states[0], now_ms);
            assert!(remote.advance_time(now_ms.wrapping_add(REMOTE_UNSTABLE_MS)));
            assert!(remote.is_unstable());
            assert!(remote.is_frozen());
        }
        assert_eq!(remote.len(), REMOTE_SNAPSHOT_CAPACITY);
    });
}
