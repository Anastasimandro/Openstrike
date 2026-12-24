// Copyright (c) 2026 OpenStrike Project
// interpolate.rs is part of OpenStrike.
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

//! Remote interpolation of task `14b-1`
//! (`multiplayer/04_SNAPSHOTS_PREDICCION.md` §7–§8): 100 ms render delay,
//! linear position, shortest-path angles across `±180°`, no extrapolation,
//! 20 Hz snapshots rendered smoothly at 64 Hz, the `u32` tick wrap, property
//! checks for the wrap and the angle seam and zero allocations.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::math::Vec3;
use openstrike_core::net::interpolate::{
    interpolate_angle_deg, interpolate_at, interpolate_between, interpolate_position,
    InterpolatedPose, RemoteRenderClock, RenderTick, REMOTE_RENDER_DELAY_MS,
    REMOTE_RENDER_DELAY_TICKS,
};
use openstrike_core::net::remote::{RemotePlayer, RemoteSnapshot};
use openstrike_core::net::snapshot::PlayerState;
use openstrike_core::types::TICK_RATE;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

const EPSILON: f32 = 1e-3;

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() <= EPSILON
}

/// A valid remote state at `pos` with zero angles and full health.
fn state(pos: Vec3, yaw: i16, pitch: i16) -> PlayerState {
    PlayerState {
        id: 2,
        pos,
        vel: Vec3::new(10.0, 0.0, -5.0),
        yaw,
        pitch,
        hp: 100,
        flags: 0,
    }
}

/// A valid remote snapshot with automatic `alive = true`.
fn snapshot(server_tick: u32, pos: Vec3, yaw: i16, pitch: i16) -> RemoteSnapshot {
    RemoteSnapshot {
        server_tick,
        pos,
        vel: Vec3::new(10.0, 0.0, -5.0),
        yaw,
        pitch,
        hp: 100,
        flags: 0,
        alive: true,
    }
}

/// Signed angular difference wrapped to `[-180, 180)`.
fn angle_delta(from: f32, to: f32) -> f32 {
    let mut delta = (to - from) % 360.0;
    if delta < -180.0 {
        delta += 360.0;
    } else if delta >= 180.0 {
        delta -= 360.0;
    }
    delta
}

fn angle_equivalent(a: f32, b: f32) -> bool {
    angle_delta(a, b).abs() <= EPSILON
}

/// The delay is the provisional 100 ms of `H-05` = 6.4 ticks at 64 Hz, and
/// the clock turns snapshot ticks plus injected milliseconds into that render
/// time without using the local alpha.
#[test]
#[allow(clippy::cast_precision_loss)] // 64 and 100 are exact in f32
fn delay_is_100_ms_and_6_4_ticks() {
    assert_eq!(REMOTE_RENDER_DELAY_MS, 100);
    assert!(approx(REMOTE_RENDER_DELAY_TICKS, 6.4));
    let expected_ticks = REMOTE_RENDER_DELAY_MS as f32 * (TICK_RATE as f32) / 1000.0;
    assert!(approx(REMOTE_RENDER_DELAY_TICKS, expected_ticks));

    let mut clock = RemoteRenderClock::new();
    assert_eq!(clock.latest_tick(), None);
    assert_eq!(clock.latest_ms(), None);
    assert_eq!(clock.render_time(0), None);

    assert!(clock.record(1_000, 10_000));
    assert_eq!(clock.latest_tick(), Some(1_000));
    assert_eq!(clock.latest_ms(), Some(10_000));

    let now = clock.render_time(10_000).expect("a render tick exists");
    assert_eq!(now.tick, 993);
    assert!(approx(now.fraction, 0.6));

    let after_50 = clock.render_time(10_050).expect("a render tick exists");
    assert_eq!(after_50.tick, 996);
    assert!(approx(after_50.fraction, 0.8));

    let after_100 = clock.render_time(10_100).expect("a render tick exists");
    assert_eq!(after_100.tick, 1_000);
    assert!(approx(after_100.fraction, 0.0));

    let after_200 = clock.render_time(10_200).expect("a render tick exists");
    assert_eq!(after_200.tick, 1_006);
    assert!(approx(after_200.fraction, 0.4));

    // Time before the latest reception counts as zero elapsed.
    assert_eq!(clock.render_time(9_000), Some(now));
}

/// The clock only moves forward (wrap-safe) and its render tick crosses the
/// `u32` wrap without a jump.
#[test]
fn clock_accepts_only_newer_ticks_and_handles_wrap() {
    let mut clock = RemoteRenderClock::new();
    assert!(clock.record(u32::MAX - 1, 0));
    assert_eq!(clock.latest_tick(), Some(u32::MAX - 1));
    assert_eq!(clock.latest_ms(), Some(0));

    // Duplicate and older snapshots are ignored and do not refresh the time.
    assert!(!clock.record(u32::MAX - 1, 10));
    assert!(!clock.record(u32::MAX - 2, 20));
    assert_eq!(clock.latest_tick(), Some(u32::MAX - 1));
    assert_eq!(clock.latest_ms(), Some(0));

    // Crossing the wrap: 0 is newer than u32::MAX - 1.
    assert!(clock.record(0, 50));
    assert_eq!(clock.latest_tick(), Some(0));
    assert!(!clock.record(u32::MAX, 60));
    assert!(!clock.record(0, 70));
    assert_eq!(clock.latest_ms(), Some(50));

    let before = clock.render_time(50).expect("a render tick exists");
    assert_eq!(before.tick, u32::MAX - 6);
    assert!(approx(before.fraction, 0.6));

    let at_delay = clock.render_time(150).expect("a render tick exists");
    assert_eq!(at_delay.tick, 0);
    assert!(approx(at_delay.fraction, 0.0));

    let later = clock.render_time(250).expect("a render tick exists");
    assert_eq!(later.tick, 6);
    assert!(approx(later.fraction, 0.4));
}

/// Position interpolation is linear, clamped and continuous between snapshots.
#[test]
#[allow(clippy::cast_precision_loss)] // test fractions come from small u16 counts
fn position_interpolates_linearly_and_continuously() {
    let from = Vec3::new(0.0, 0.0, 0.0);
    let to = Vec3::new(30.0, 30.0, -15.0);

    assert_eq!(interpolate_position(from, to, 0.0), from);
    let quarter = interpolate_position(from, to, 0.25);
    assert!(approx(quarter.x, 7.5) && approx(quarter.y, 7.5) && approx(quarter.z, -3.75));
    let half = interpolate_position(from, to, 0.5);
    assert!(approx(half.x, 15.0) && approx(half.y, 15.0) && approx(half.z, -7.5));
    assert_eq!(interpolate_position(from, to, 1.0), to);

    // Clamped fractions never extrapolate; NaN keeps the starting pose.
    assert_eq!(interpolate_position(from, to, -2.0), from);
    assert_eq!(interpolate_position(from, to, 2.0), to);
    assert_eq!(interpolate_position(from, to, f32::NAN), from);

    // Non-finite endpoints fall back to the finite one.
    let nan = Vec3::new(f32::NAN, 0.0, 0.0);
    let infinity = Vec3::new(0.0, f32::INFINITY, 0.0);
    assert_eq!(interpolate_position(nan, to, 0.5), to);
    assert_eq!(interpolate_position(from, infinity, 0.5), from);

    // Equal steps of the fraction move by the same delta.
    let mut previous = interpolate_position(from, to, 0.0);
    let mut previous_delta = Vec3::ZERO;
    for step in 1_u16..=100 {
        let fraction = f32::from(step) / 100.0;
        let current = interpolate_position(from, to, fraction);
        let delta = current.sub(previous);
        if step > 1 {
            assert!(delta.sub(previous_delta).length() <= EPSILON);
        }
        previous = current;
        previous_delta = delta;
    }
    assert!(previous.sub(to).length() <= EPSILON);
}

/// Angles rotate along the shortest path, including across the `±180°` seam.
#[test]
fn angles_follow_the_shortest_path() {
    assert!(angle_equivalent(
        interpolate_angle_deg(170.0, -170.0, 0.5),
        180.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(-170.0, 170.0, 0.5),
        -180.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(179.0, -179.0, 0.5),
        180.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(10.0, 350.0, 0.5),
        0.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(350.0, 10.0, 0.5),
        0.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(0.0, 90.0, 0.25),
        22.5
    ));

    // Endpoints, wrap and clamp.
    assert!(angle_equivalent(
        interpolate_angle_deg(170.0, -170.0, 0.0),
        170.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(170.0, -170.0, 1.0),
        -170.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(-170.0, 170.0, 2.0),
        170.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(170.0, -170.0, -1.0),
        170.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(170.0, -170.0, f32::NAN),
        170.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(0.0, 360.0, 0.5),
        0.0
    ));

    // Non-finite angles degrade to the finite endpoint or zero.
    assert!(angle_equivalent(
        interpolate_angle_deg(f32::NAN, 90.0, 0.5),
        90.0
    ));
    assert!(angle_equivalent(
        interpolate_angle_deg(90.0, f32::NAN, 0.5),
        90.0
    ));
    assert!(approx(interpolate_angle_deg(f32::NAN, f32::NAN, 0.5), 0.0));
}

/// Property check of the shortest angular arc and the `±180°` seam over a
/// grid of angles and fractions.
#[test]
fn angle_property_shortest_arc_and_seam() {
    let angles: &[f32] = if cfg!(miri) {
        &[-180.0, -170.0, 170.0, 180.0]
    } else {
        &[
            -540.0, -360.0, -270.0, -180.0, -179.0, -170.0, -90.0, -1.0, 0.0, 1.0, 90.0, 170.0,
            179.0, 180.0, 270.0, 360.0, 540.0,
        ]
    };
    let fractions = [0.0_f32, 0.25, 0.5, 0.75, 1.0];

    for &from in angles {
        for &to in angles {
            let delta = angle_delta(from, to);
            assert!((-180.0..180.0).contains(&delta));
            for &fraction in &fractions {
                let result = interpolate_angle_deg(from, to, fraction);
                assert!((-180.0..180.0).contains(&result));
                assert!(angle_equivalent(result, from + delta * fraction));
                // The path taken from `from` never exceeds the shortest arc.
                let travelled = angle_delta(from, result).abs();
                assert!(travelled <= delta.abs() * fraction + 2.0 * EPSILON);
            }
        }
    }
}

/// Before the oldest snapshot and after the newest one there is no
/// extrapolation: the corresponding stored pose is kept.
#[test]
fn missing_next_snapshot_never_extrapolates() {
    let mut remote = RemotePlayer::new();
    let first = state(Vec3::new(100.0, 0.0, 0.0), 17_000, -500);
    assert!(remote.record(100, &first, 1_000));

    let single_before = interpolate_at(
        &remote,
        RenderTick {
            tick: 99,
            fraction: 0.75,
        },
    )
    .expect("one snapshot exists");
    assert_eq!(single_before.pos, Vec3::new(100.0, 0.0, 0.0));
    assert!(angle_equivalent(single_before.yaw, 170.0));
    assert!(approx(single_before.pitch, -5.0));

    let single_after = interpolate_at(
        &remote,
        RenderTick {
            tick: 200,
            fraction: 0.5,
        },
    )
    .expect("one snapshot exists");
    assert_eq!(single_after, single_before);

    let second = state(Vec3::new(140.0, 0.0, 0.0), -17_000, 0);
    assert!(remote.record(104, &second, 1_100));

    let middle = interpolate_at(
        &remote,
        RenderTick {
            tick: 102,
            fraction: 0.0,
        },
    )
    .expect("two snapshots exist");
    assert_eq!(middle.pos, Vec3::new(120.0, 0.0, 0.0));
    assert!(angle_equivalent(middle.yaw, 180.0));

    let before_oldest = interpolate_at(
        &remote,
        RenderTick {
            tick: 80,
            fraction: 0.625,
        },
    )
    .expect("two snapshots exist");
    assert_eq!(before_oldest.pos, Vec3::new(100.0, 0.0, 0.0));

    let on_newest = interpolate_at(
        &remote,
        RenderTick {
            tick: 104,
            fraction: 0.0,
        },
    )
    .expect("two snapshots exist");
    assert_eq!(on_newest.pos, Vec3::new(140.0, 0.0, 0.0));
    assert!(angle_equivalent(on_newest.yaw, -170.0));

    // Render time past the newest snapshot keeps the last pose.
    let after_newest = interpolate_at(
        &remote,
        RenderTick {
            tick: 104,
            fraction: 0.5,
        },
    )
    .expect("two snapshots exist");
    assert_eq!(after_newest.pos, Vec3::new(140.0, 0.0, 0.0));

    let far_after = interpolate_at(
        &remote,
        RenderTick {
            tick: 150,
            fraction: 0.25,
        },
    )
    .expect("two snapshots exist");
    assert_eq!(far_after.pos, Vec3::new(140.0, 0.0, 0.0));

    assert_eq!(
        interpolate_at(&RemotePlayer::new(), RenderTick::default()),
        None
    );
}

/// The two-snapshot helper blends position and shortest-path angles and keeps
/// exact endpoints.
#[test]
fn interpolate_between_handles_pose_and_seam() {
    let from = snapshot(10, Vec3::new(0.0, 0.0, 0.0), 17_000, -4_500);
    let to = snapshot(13, Vec3::new(30.0, 9.0, -6.0), -17_000, 4_500);

    let start: InterpolatedPose = interpolate_between(&from, &to, 0.0);
    assert_eq!(start.pos, from.pos);
    assert!(angle_equivalent(start.yaw, 170.0));
    assert!(approx(start.pitch, -45.0));

    let half = interpolate_between(&from, &to, 0.5);
    assert_eq!(half.pos, Vec3::new(15.0, 4.5, -3.0));
    assert!(angle_equivalent(half.yaw, 180.0));
    assert!(approx(half.pitch, 0.0));

    let end = interpolate_between(&from, &to, 1.0);
    assert_eq!(end.pos, to.pos);
    assert!(angle_equivalent(end.yaw, -170.0));
    assert!(approx(end.pitch, 45.0));
}

/// Twenty-hertz snapshots of a player moving at constant speed render smoothly
/// at 64 Hz with the 100 ms delay: monotonic, with every 64 Hz frame advancing
/// (never a 20 Hz freeze-then-jump) and staying near the ideal render time,
/// across snapshot arrivals too. At an arrival the 3-snapshot ring can span
/// just under the 100 ms delay (6.4 ticks), so the pose clamps to the oldest
/// snapshot for that one frame instead of extrapolating; the step stays
/// bounded by that 0.4-tick quantization.
#[test]
#[allow(clippy::cast_precision_loss)] // ticks and milliseconds are tiny in f32
fn twenty_hz_snapshots_render_smoothly_at_64_hz() {
    let mut remote = RemotePlayer::new();
    let mut clock = RemoteRenderClock::new();
    let mut next_snapshot_index = 0_u32;
    let mut previous_x: Option<f32> = None;
    let mut max_step = 0.0_f32;
    let mut checked_frames = 0_u32;

    for frame_tick in 0_u32..=64 {
        // 20 Hz on the 64 Hz grid: 16/5 ticks per snapshot (0, 3, 6, 9, 12, 16, ...).
        loop {
            let snapshot_tick = next_snapshot_index * 16 / 5;
            if snapshot_tick > frame_tick {
                break;
            }
            let position = Vec3::new(snapshot_tick as f32, 0.0, 0.0);
            let sample = state(position, 0, 0);
            let arrival_ms = (u64::from(snapshot_tick) * 1000 + 32) / 64;
            assert!(remote.record(snapshot_tick, &sample, arrival_ms));
            assert!(clock.record(snapshot_tick, arrival_ms));
            next_snapshot_index += 1;
        }

        let now_ms = (u64::from(frame_tick) * 1000 + 32) / 64;
        let render = clock.render_time(now_ms).expect("a render tick exists");
        let pose = interpolate_at(&remote, render).expect("a remote pose exists");

        if frame_tick >= 20 {
            let ideal = frame_tick as f32 - REMOTE_RENDER_DELAY_TICKS;
            assert!(
                (pose.pos.x - ideal).abs() <= 0.5,
                "frame {frame_tick}: x={} ideal={ideal}",
                pose.pos.x
            );
            if let Some(previous) = previous_x {
                let step = pose.pos.x - previous;
                // Every frame moves: no 20 Hz hold (0) and no 20 Hz jump (3-4).
                assert!(step > 0.4 && step < 1.6, "frame {frame_tick}: step={step}");
                max_step = max_step.max(step.abs());
            }
            previous_x = Some(pose.pos.x);
            checked_frames += 1;
        }
    }

    assert!(checked_frames >= 40);
    assert!(max_step <= 1.5, "max step {max_step} is not smooth");
}

/// Property check across the `u32` tick wrap: snapshots and fractional render
/// ticks near `u32::MAX`/0 interpolate linearly without a jump, and the
/// endpoints before the oldest and after the newest stay static.
#[test]
#[allow(clippy::cast_precision_loss)] // relative ticks are small integers in f32
fn tick_wrap_interpolation_is_continuous_property() {
    let bases = [u32::MAX - 5, u32::MAX, 0, 5, u32::MAX - 1];
    let base_count = if cfg!(miri) { 2 } else { bases.len() };

    for &base in bases.iter().take(base_count) {
        let mut remote = RemotePlayer::new();
        let samples = [(0_u32, 0.0_f32), (3, 30.0), (6, 60.0)];
        for &(offset, x) in &samples {
            let tick = base.wrapping_add(offset);
            let sample = state(Vec3::new(x, 0.0, 0.0), 0, 0);
            assert!(remote.record(tick, &sample, u64::from(offset) * 16));
        }

        let mut previous_x: Option<f32> = None;
        for step in 0..=24_u32 {
            let whole = step / 4;
            let remainder = step % 4;
            let render = RenderTick {
                tick: base.wrapping_add(whole),
                fraction: remainder as f32 * 0.25,
            };
            let pose = interpolate_at(&remote, render).expect("snapshots exist");
            let relative = whole as f32 + remainder as f32 * 0.25;
            let expected_x = relative * 10.0;
            assert!(
                approx(pose.pos.x, expected_x),
                "base {base} step {step}: x={} expected={expected_x}",
                pose.pos.x
            );
            if let Some(previous) = previous_x {
                assert!(
                    approx(pose.pos.x - previous, 2.5),
                    "base {base} step {step}: discontinuity"
                );
            }
            previous_x = Some(pose.pos.x);
        }

        let before = interpolate_at(
            &remote,
            RenderTick {
                tick: base.wrapping_sub(1),
                fraction: 0.5,
            },
        )
        .expect("snapshots exist");
        assert!(approx(before.pos.x, 0.0));

        let after = interpolate_at(
            &remote,
            RenderTick {
                tick: base.wrapping_add(7),
                fraction: 0.5,
            },
        )
        .expect("snapshots exist");
        assert!(approx(after.pos.x, 60.0));
    }
}

/// Recording snapshots, advancing the clock, interpolating positions/angles
/// and querying a remote player make no heap allocations.
#[test]
fn interpolation_operations_do_not_allocate() {
    let samples = [
        state(Vec3::new(0.0, 0.0, 0.0), 17_000, -4_500),
        state(Vec3::new(10.0, 0.0, -10.0), -17_000, 4_500),
        state(Vec3::new(20.0, 0.0, -20.0), 0, 0),
    ];
    let snapshots = [
        snapshot(0, Vec3::new(0.0, 0.0, 0.0), 17_000, -4_500),
        snapshot(3, Vec3::new(10.0, 0.0, -10.0), -17_000, 4_500),
    ];
    let empty = RemotePlayer::new();

    assert_no_alloc(|| {
        let mut remote = RemotePlayer::new();
        let mut clock = RemoteRenderClock::new();
        let mut tick = u32::MAX - 1;
        let mut now_ms = 0_u64;
        for _ in 0..ALLOC_CYCLES {
            for (index, sample) in samples.iter().enumerate() {
                let offset = u64::try_from(index).unwrap_or(0) * 15;
                let arrival = now_ms.wrapping_add(offset);
                assert!(remote.record(tick, sample, arrival));
                assert!(clock.record(tick, arrival));
                let render = clock
                    .render_time(arrival.wrapping_add(20))
                    .unwrap_or_default();
                let _ = interpolate_at(&remote, render);
                let _ = interpolate_position(samples[0].pos, samples[2].pos, 0.5);
                let _ = interpolate_angle_deg(170.0, -170.0, 0.25);
                tick = tick.wrapping_add(3);
            }
            let _ = interpolate_between(&snapshots[0], &snapshots[1], 0.5);
            let _ = interpolate_at(&empty, RenderTick::default());
            now_ms = now_ms.wrapping_add(100);
        }
    });
}
