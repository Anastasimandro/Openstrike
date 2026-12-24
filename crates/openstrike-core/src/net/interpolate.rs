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

//! Remote interpolation (`14b-1`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`
//! §7–§8): linear position interpolation, shortest-path angular interpolation
//! and the remote render clock with its own ~100 ms delay.
//!
//! The remote render time is `latest_server_tick + elapsed - delay`, expressed
//! as a fractional 64 Hz tick ([`RenderTick`]). It advances with injected
//! milliseconds and never uses the local renderer's `alpha`. The delay is
//! [`REMOTE_RENDER_DELAY_MS`] (100 ms, provisional `H-05`) = 6.4 ticks at
//! 64 Hz. Tick comparisons use the wrap-safe signed difference of `u32`, so
//! the clock keeps working across the tick wrap.
//!
//! [`interpolate_at`] blends between the two stored snapshots of a
//! [`RemotePlayer`] that surround the render tick. Before the oldest snapshot
//! it keeps the oldest pose; with no next snapshot (or after the newest one) it
//! keeps the last pose. Nothing is extrapolated and nothing allocates.

// Whether an accessor is `const` is not part of the `14b-1` contract and the
// answer differs between nightlies, as in `remote.rs`.
#![allow(clippy::missing_const_for_fn)]
// FMA rounds differently from the C baseline (`04_REFERENCIA_C99.md` §6).
#![allow(clippy::suboptimal_flops)]

use crate::math::Vec3;
use crate::net::remote::{RemotePlayer, RemoteSnapshot};
use crate::types::TICK_RATE;

/// Remote render delay in milliseconds: 100 ms (provisional, `H-05`).
pub const REMOTE_RENDER_DELAY_MS: u32 = 100;

/// Remote render delay in ticks at 64 Hz: 6.4 ticks for 100 ms.
pub const REMOTE_RENDER_DELAY_TICKS: f32 = 6.4;

/// Full turn in degrees.
const FULL_TURN_DEG: f32 = 360.0;

/// Half turn in degrees.
const HALF_TURN_DEG: f32 = 180.0;

/// A fractional tick of the 64 Hz simulation clock.
///
/// `tick` is the integer part (wrapping `u32`) and `fraction` is the
/// fractional part in `[0, 1)`. [`RemoteRenderClock`] always returns a valid
/// value; the helper functions accept any value and clamp a non-finite or
/// out-of-range fraction.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderTick {
    /// Integer part of the render tick.
    pub tick: u32,
    /// Fractional part of the render tick, in `[0, 1)`.
    pub fraction: f32,
}

/// A remote pose ready to render: interpolated position and angles.
///
/// `pos` is in world units. `yaw` and `pitch` are in degrees; `yaw` is wrapped
/// to `[-180, 180)` and both are blended along the shortest angular path.
/// Discrete snapshot fields (health, flags, `alive`) are not interpolated and
/// stay on the governing [`RemoteSnapshot`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InterpolatedPose {
    /// Interpolated feet position in world units.
    pub pos: Vec3,
    /// Interpolated yaw in degrees, wrapped to `[-180, 180)`.
    pub yaw: f32,
    /// Interpolated pitch in degrees, wrapped to `[-180, 180)`.
    pub pitch: f32,
}

/// Render clock of remote players: latest snapshot tick plus injected time
/// minus the fixed remote render delay.
///
/// The clock only depends on snapshot ticks and reception timestamps, never on
/// a wall clock or on the local renderer's `alpha`. It is `Copy` and allocates
/// nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteRenderClock {
    latest_tick: u32,
    latest_ms: u64,
    has_snapshot: bool,
}

impl RemoteRenderClock {
    /// Creates an empty clock with no snapshot recorded.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            latest_tick: 0,
            latest_ms: 0,
            has_snapshot: false,
        }
    }

    /// Records a snapshot of tick `server_tick` received at `now_ms`.
    ///
    /// Returns `true` when the snapshot becomes the latest one. An older or
    /// duplicate tick (wrap-safe comparison) is ignored and leaves the clock
    /// untouched.
    pub fn record(&mut self, server_tick: u32, now_ms: u64) -> bool {
        if self.has_snapshot && tick_diff(server_tick, self.latest_tick) <= 0 {
            return false;
        }
        self.latest_tick = server_tick;
        self.latest_ms = now_ms;
        self.has_snapshot = true;
        true
    }

    /// Latest recorded snapshot tick, or `None` when empty.
    #[must_use]
    pub fn latest_tick(&self) -> Option<u32> {
        if self.has_snapshot {
            Some(self.latest_tick)
        } else {
            None
        }
    }

    /// Injection time of the latest recorded snapshot in milliseconds.
    #[must_use]
    pub fn latest_ms(&self) -> Option<u64> {
        if self.has_snapshot {
            Some(self.latest_ms)
        } else {
            None
        }
    }

    /// Remote render time at `now_ms`: latest tick plus elapsed time minus
    /// [`REMOTE_RENDER_DELAY_MS`], as a fractional 64 Hz tick.
    ///
    /// Returns `None` before the first snapshot. `now_ms` before the reception
    /// time counts as zero elapsed. The tick wrap is handled by the wrapping
    /// `u32` arithmetic on the integer part, and the fractional part stays in
    /// `[0, 1)`.
    #[must_use]
    pub fn render_time(&self, now_ms: u64) -> Option<RenderTick> {
        if !self.has_snapshot {
            return None;
        }
        let elapsed_ms = now_ms.saturating_sub(self.latest_ms);
        let elapsed_ticks_mt = i64::try_from(elapsed_ms)
            .unwrap_or(i64::MAX)
            .saturating_mul(i64::from(TICK_RATE));
        let delay_ticks_mt = i64::from(REMOTE_RENDER_DELAY_MS) * i64::from(TICK_RATE);
        let offset_ticks_mt = elapsed_ticks_mt.saturating_sub(delay_ticks_mt);
        let whole = offset_ticks_mt.div_euclid(1000);
        let remainder = u16::try_from(offset_ticks_mt.rem_euclid(1000)).unwrap_or(0);
        let fraction = f32::from(remainder) / 1000.0;
        let tick = if whole >= 0 {
            let delta = u32::try_from(whole).unwrap_or(u32::MAX);
            self.latest_tick.wrapping_add(delta)
        } else {
            let delta = u32::try_from(whole.unsigned_abs()).unwrap_or(u32::MAX);
            self.latest_tick.wrapping_sub(delta)
        };
        Some(RenderTick { tick, fraction })
    }
}

/// Linearly interpolates `from` to `to` by `fraction`.
///
/// The fraction is clamped to `0..=1` and a non-finite fraction keeps `from`.
/// Non-finite endpoints fall back to the other finite endpoint. No
/// extrapolation is possible and no allocation happens.
#[must_use]
pub fn interpolate_position(from: Vec3, to: Vec3, fraction: f32) -> Vec3 {
    if !vec3_finite(from) {
        return to;
    }
    if !vec3_finite(to) {
        return from;
    }
    let t = clamped_fraction(fraction);
    from.add(to.sub(from).scale(t))
}

/// Interpolates an angle in degrees along the shortest path.
///
/// The result is wrapped to `[-180, 180)`, so a move across the `±180°` seam
/// takes the short way round (for example `170° -> -170°` passes through
/// `±180°` and not through `0°`). The fraction is clamped to `0..=1`; a
/// non-finite fraction keeps the starting angle. If one endpoint is
/// non-finite the other finite endpoint is used; if both are non-finite the
/// result is `0°`.
#[must_use]
pub fn interpolate_angle_deg(from_deg: f32, to_deg: f32, fraction: f32) -> f32 {
    if !from_deg.is_finite() {
        if to_deg.is_finite() {
            return normalize_angle_deg(to_deg);
        }
        return 0.0;
    }
    if !to_deg.is_finite() {
        return normalize_angle_deg(from_deg);
    }
    let t = clamped_fraction(fraction);
    let delta = normalize_angle_deg(to_deg - from_deg);
    normalize_angle_deg(from_deg + delta * t)
}

/// Interpolates between two remote snapshots by `fraction`.
///
/// Position is linear; yaw and pitch (stored as degrees ×100 in the snapshot)
/// follow the shortest angular path and are returned in degrees. Just like
/// [`interpolate_position`] and [`interpolate_angle_deg`], the fraction is
/// clamped and a non-finite endpoint keeps the other one.
#[must_use]
pub fn interpolate_between(
    from: &RemoteSnapshot,
    to: &RemoteSnapshot,
    fraction: f32,
) -> InterpolatedPose {
    let t = clamped_fraction(fraction);
    InterpolatedPose {
        pos: interpolate_position(from.pos, to.pos, t),
        yaw: interpolate_angle_deg(f32::from(from.yaw) / 100.0, f32::from(to.yaw) / 100.0, t),
        pitch: interpolate_angle_deg(
            f32::from(from.pitch) / 100.0,
            f32::from(to.pitch) / 100.0,
            t,
        ),
    }
}

/// Interpolates a remote player's pose at `render`.
///
/// The stored snapshots of `remote` are searched with the wrap-safe tick
/// comparison. The render tick must fall between two snapshots for blending
/// (`fraction` of the interval from the older to the newer one); before the
/// oldest snapshot the oldest pose is kept, and when there is no next snapshot
/// (including after the newest one) the last pose is kept. Nothing is
/// extrapolated. Returns `None` only when no snapshot is stored.
#[must_use]
pub fn interpolate_at(remote: &RemotePlayer, render: RenderTick) -> Option<InterpolatedPose> {
    let snapshots = remote.snapshots();
    let oldest = snapshots.first().copied()?;
    let fraction = clamped_fraction(render.fraction);
    let mut from: Option<RemoteSnapshot> = None;
    let mut to: Option<RemoteSnapshot> = None;
    for snapshot in snapshots {
        if tick_diff(snapshot.server_tick, render.tick) <= 0 {
            from = Some(*snapshot);
        } else {
            to = Some(*snapshot);
            break;
        }
    }
    let Some(from) = from else {
        return Some(pose_from_snapshot(&oldest));
    };
    let Some(to) = to else {
        return Some(pose_from_snapshot(&from));
    };
    let span = tick_diff(to.server_tick, from.server_tick);
    let elapsed = tick_diff(render.tick, from.server_tick);
    if span <= 0 || elapsed < 0 {
        return Some(pose_from_snapshot(&from));
    }
    let t = (ticks_as_f32(elapsed) + fraction) / ticks_as_f32(span);
    Some(interpolate_between(&from, &to, t))
}

/// Clamps an interpolation fraction to `0..=1`; NaN keeps the start (0).
#[inline]
fn clamped_fraction(fraction: f32) -> f32 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

/// Wraps a finite angle in degrees to `[-180, 180)`.
#[inline]
fn normalize_angle_deg(deg: f32) -> f32 {
    let wrapped = (deg + HALF_TURN_DEG) % FULL_TURN_DEG;
    let positive = if wrapped < 0.0 {
        wrapped + FULL_TURN_DEG
    } else {
        wrapped
    };
    positive - HALF_TURN_DEG
}

/// Static pose of one snapshot without blending.
#[inline]
fn pose_from_snapshot(snapshot: &RemoteSnapshot) -> InterpolatedPose {
    InterpolatedPose {
        pos: snapshot.pos,
        yaw: normalize_angle_deg(f32::from(snapshot.yaw) / 100.0),
        pitch: normalize_angle_deg(f32::from(snapshot.pitch) / 100.0),
    }
}

/// True when every component of `value` is finite.
#[inline]
fn vec3_finite(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

/// Wrap-safe ordering of two `u32` server ticks: negative when `a < b`.
#[inline]
fn tick_diff(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b).cast_signed()
}

/// Tick counts inside the 3-snapshot window are tiny and exact in `f32`.
#[inline]
#[allow(clippy::cast_precision_loss)]
fn ticks_as_f32(ticks: i32) -> f32 {
    ticks as f32
}
