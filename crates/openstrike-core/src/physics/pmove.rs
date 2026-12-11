// Copyright (c) 2026 OpenStrike Project
// pmove.rs is part of OpenStrike.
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

//! `pmove`: the player movement tick (task `M-6`).
//!
//! This module is the Rust port of `legacy-c/src/physics/pmove.c`. The order of
//! the twelve steps is the one documented in
//! `sistemas/02_FISICA_Y_COLISIONES.md` §2 and verified against the legacy
//! commit `020517a`; changing it requires reviewing ramps, step-up and crouch
//! together, so it is kept in one function instead of spread over helpers.
//!
//! - Every constant is the value of `06_REFERENCIA_GAME.md`; the test
//!   `constants_match_the_frozen_c_values` keeps them there. `SV_STEPSIZE` is
//!   `18` because `PD-1` was resolved by the user in favour of `06` (decision
//!   `D-47`), not because of the `32` of the `origin/main` C code.
//! - The tick never allocates and never writes files (`D-38`, `D-40`). Physics
//!   logging goes through [`super::log`], which is a no-op unless the
//!   `phys-log` cargo feature is enabled, and even then it only buffers.
//! - Square roots go through [`crate::math::sqrt`] and the arithmetic mirrors
//!   the C operation by operation, so Windows and Linux stay bit-identical
//!   (`D-41`, hypothesis H-19).
//!
//! The jump edge is consumed by the caller (`M-9`): [`PhysInput::jump`] is the
//! edge of one tick, and holding the key only affects the jump cut through
//! [`PhysInput::jump_held`].

// The tick mirrors the frozen C operation by operation so that the golden
// traces stay identical; FMA (`mul_add`) rounds differently (see `crate::math`).
#![allow(clippy::suboptimal_flops)]

use super::log;
use super::{
    block_ceiling, block_walls_checked, ceiling_blocked, detect_floor_swept, resolve_penetration,
    try_step_up, Broadphase, CROUCH_HEIGHT_DUCK, CROUCH_HEIGHT_STAND, GEOMETRIC_EPSILON,
    SV_STEPSIZE,
};
use crate::map::Map;
use crate::math::{sqrt, Vec3};

/// Gravity in units per second squared (`SV_GRAVITY`).
pub const SV_GRAVITY: f32 = 800.0;

/// Downward speed cap in units per second (`SV_MAXVELOCITY`).
pub const SV_MAXVELOCITY: f32 = 3500.0;

/// Ground friction coefficient (`SV_FRICTION`).
pub const SV_FRICTION: f32 = 5.5;

/// Speed below which the ground control speed is used (`SV_STOPSPEED`).
pub const SV_STOPSPEED: f32 = 80.0;

/// Ground acceleration coefficient (`SV_ACCELERATE`).
pub const SV_ACCELERATE: f32 = 5.5;

/// Air acceleration coefficient (`SV_AIRACCELERATE`, CS:GO value).
pub const SV_AIRACCELERATE: f32 = 12.0;

/// Air wish speed: only a well-measured strafe gains speed (`AIR_WISH_SPEED`).
pub const AIR_WISH_SPEED: f32 = 30.0;

/// Continuous horizontal speed cap in the air (`BHOP_MAX_SPEED`).
pub const BHOP_MAX_SPEED: f32 = 320.0;

/// Ticks after landing without friction, the bhop window (`BHOP_GRACE_TICKS`).
pub const BHOP_GRACE_TICKS: u8 = 6;

/// Running speed (`SPEED_RUN`).
pub const SPEED_RUN: f32 = 250.0;

/// Walking speed (`SPEED_WALK`).
pub const SPEED_WALK: f32 = 130.0;

/// Crouched speed (`SPEED_DUCK`).
pub const SPEED_DUCK: f32 = 85.0;

/// Vertical impulse of a jump, in units per second (`JUMP_IMPULSE`).
// The literal of `06` has more digits than an `f32` keeps; it is kept verbatim
// so the value stays diff-able against the C header, and it rounds to the same
// `f32` as the shorter form clippy suggests.
#[allow(clippy::excessive_precision)]
pub const JUMP_IMPULSE: f32 = 301.993_012;

/// Eye height standing, in units above the feet (`VIEW_HEIGHT_STAND`).
pub const VIEW_HEIGHT_STAND: f32 = 64.0;

/// Eye height crouched, in units above the feet (`VIEW_HEIGHT_DUCK`).
pub const VIEW_HEIGHT_DUCK: f32 = 28.0;

/// Vertical speed a rising jump is cut to when the key is released
/// (`JUMP_CUT_VEL`).
pub const JUMP_CUT_VEL: f32 = 120.0;

/// Ticks after leaving the ground during which a jump still works
/// (`COYOTE_TICKS`).
pub const COYOTE_TICKS: u8 = 2;

/// Ticks a jump press is remembered before landing (`JUMP_BUFFER_TICKS`).
pub const JUMP_BUFFER_TICKS: u8 = 3;

/// Ticks the crouch box takes to travel between 72 and 36 units
/// (`CROUCH_TRANSITION_TICKS`).
pub const CROUCH_TRANSITION_TICKS: u8 = 8;

/// Smallest wish direction length that counts as movement.
const MIN_WISH_LENGTH: f32 = 0.001;

/// Smallest horizontal speed that friction still acts on.
const MIN_FRICTION_SPEED: f32 = 0.1;

/// Ramp snap threshold: faces above it are floors, below it are ramps.
const RAMP_NORMAL_Y_MAX: f32 = 0.95;

/// A ramp must still be a floor, not a vertical face.
const RAMP_NORMAL_Y_MIN: f32 = 0.001;

/// One tick of player input.
///
/// `jump` is the rising edge of SPACE for this tick (the caller owns the edge,
/// `M-9`); `jump_held` is the key state, used only by the jump cut.
// The four flags mirror the C `PhysInput` one to one; turning them into enums
// would change the ported interface and the input of the golden cases.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhysInput {
    /// Desired movement direction, normalised on the XZ plane by the caller.
    pub wish_dir: Vec3,
    /// Rising edge of the jump key for this tick.
    pub jump: bool,
    /// Jump key still held (`variable jump height`).
    pub jump_held: bool,
    /// Crouch key held.
    pub crouch: bool,
    /// Walk key held (`SPEED_WALK` instead of `SPEED_RUN`).
    pub walk: bool,
}

/// The complete movement state of one player.
///
/// Every field is initialised by [`PhysPlayer::default`] (finding F-21: the C
/// code left `saltar_held` uninitialised); [`PhysPlayer::at`] is the spawn
/// constructor.
// Four independent flags (`on_ground`, `crouched`, `walking`, `hull_pass`): they
// are the state the C tick carried as separate booleans, not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysPlayer {
    /// Position of the feet in Hammer units.
    pub pos: Vec3,
    /// Velocity in units per second.
    pub vel: Vec3,
    /// True when the player rests on a floor.
    pub on_ground: bool,
    /// True while the crouch key keeps the box low.
    pub crouched: bool,
    /// True while the walk key is held.
    pub walking: bool,
    /// Consecutive ticks on the ground, saturating at 255 (bhop window).
    pub ticks_on_ground: u8,
    /// Ticks left of the coyote window.
    pub coyote_ticks: u8,
    /// Ticks left of the jump buffer.
    pub jump_buffer_ticks: u8,
    /// Current box height, interpolated between 36 and 72 units.
    pub crouch_height: f32,
    /// Box height the transition is heading to.
    pub crouch_target: f32,
    /// Ticks left of the crouch transition; 0 means at rest.
    pub crouch_transition: u8,
    /// True when the parts of the hull pass (`HULL-1`) that the C tick has no
    /// equivalent of are active: the floor under the rim of the box holds the
    /// player up, so it can stand on the edge of a ledge, and the head stops
    /// under a ceiling. The golden traces record the C tick, where the player
    /// falls the moment the axis leaves an edge and a jump goes through a
    /// ceiling, and turn it off. The other fixes (corners, slope limit, fast
    /// falls, step clearance) only act where the C tick was wrong and are always
    /// on.
    pub hull_pass: bool,
    /// Ticks whose wall gather hit
    /// [`BLOCK_MAX_CANDIDATES`](super::collision::BLOCK_MAX_CANDIDATES),
    /// saturating. A map with more than 1,024 triangles in a 66 u cell is a map
    /// error: the extra triangles are dropped, so the count is the only signal
    /// (`HULL-2`).
    pub wall_overflows: u32,
}

impl Default for PhysPlayer {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            on_ground: false,
            crouched: false,
            walking: false,
            ticks_on_ground: 0,
            coyote_ticks: 0,
            jump_buffer_ticks: 0,
            crouch_height: CROUCH_HEIGHT_STAND,
            crouch_target: CROUCH_HEIGHT_STAND,
            crouch_transition: 0,
            hull_pass: true,
            wall_overflows: 0,
        }
    }
}

impl PhysPlayer {
    /// A player standing at `spawn` with no velocity (`phys_player_init`).
    #[inline]
    #[must_use]
    pub fn at(spawn: Vec3) -> Self {
        Self {
            pos: spawn,
            ..Self::default()
        }
    }

    /// Eye height above the feet, interpolated with the box (`phys_view_height`).
    #[inline]
    #[must_use]
    pub fn view_height(&self) -> f32 {
        let span = CROUCH_HEIGHT_STAND - CROUCH_HEIGHT_DUCK;
        // `clamp` keeps a NaN a NaN, exactly like the two C comparisons.
        let ratio = ((self.crouch_height - CROUCH_HEIGHT_DUCK) / span).clamp(0.0, 1.0);
        VIEW_HEIGHT_DUCK + (VIEW_HEIGHT_STAND - VIEW_HEIGHT_DUCK) * ratio
    }

    /// Runs one 64 Hz tick (`phys_tick`).
    ///
    /// `dt` is `1/64`; `broadphase` answers every collision query. `map` is kept
    /// in the signature because the C tick took it and `M-9` will pass the same
    /// pair; the queries themselves no longer need it, since the grid covers
    /// the map (`M-5`).
    // The twelve steps stay in one function on purpose: their order is the
    // contract of `sistemas/02_FISICA_Y_COLISIONES.md` §2 and splitting it would
    // hide the sequencing that ramps, step-up and crouch depend on.
    #[allow(clippy::too_many_lines)]
    pub fn tick(&mut self, input: &PhysInput, _map: &Map, broadphase: &Broadphase, dt: f32) {
        // 1. Ground state before the tick: step-up and coyote time depend on
        //    whether the player was already resting when the tick started.
        let on_ground_before = self.on_ground;
        self.walking = input.walk;

        // 2. Crouch, with the smooth transition and the ceiling check.
        self.update_crouch(input, broadphase);

        // 3. Jump buffer: a press in the air is remembered for landing.
        if input.jump && !self.on_ground {
            self.jump_buffer_ticks = JUMP_BUFFER_TICKS;
            log::event(
                log::EventKind::JumpBuffer,
                self,
                f32::from(JUMP_BUFFER_TICKS),
            );
        } else if self.jump_buffer_ticks > 0 {
            self.jump_buffer_ticks -= 1;
        }

        // 4. Variable jump height: releasing SPACE while rising cuts the jump.
        if !input.jump_held && self.vel.y > JUMP_CUT_VEL {
            self.vel.y = JUMP_CUT_VEL;
        }

        // 5. Decide the jump. It is resolved before ground/air is separated so
        //    that coyote time works: two ticks after leaving the edge still jump.
        let can_jump = self.on_ground || self.coyote_ticks > 0;
        let must_jump = input.jump || self.jump_buffer_ticks > 0;
        let has_wish = input.wish_dir.length() > MIN_WISH_LENGTH;
        let mut jump_consumed = false;

        if must_jump && can_jump {
            let from_coyote = !self.on_ground && self.coyote_ticks > 0;
            let from_buffer = self.jump_buffer_ticks > 0;
            log::jump(self, from_coyote, from_buffer);

            self.vel.y = JUMP_IMPULSE;
            self.on_ground = false;
            self.jump_buffer_ticks = 0;
            jump_consumed = true;

            if has_wish {
                accelerate(self, input.wish_dir, AIR_WISH_SPEED, SV_AIRACCELERATE, dt);
            }
            cap_bhop_speed(self);
        } else if self.on_ground {
            // 6a. On the ground: friction + acceleration. The bhop grace window
            //     skips friction for the first ticks after landing, so jumping
            //     inside it keeps the speed; arriving late has already lost it.
            if self.ticks_on_ground > BHOP_GRACE_TICKS {
                apply_friction(self, dt);
            }

            let wish_speed = if self.crouched {
                SPEED_DUCK
            } else if self.walking {
                SPEED_WALK
            } else {
                SPEED_RUN
            };
            if has_wish {
                accelerate(self, input.wish_dir, wish_speed, SV_ACCELERATE, dt);
            }
        } else {
            // 6b. In the air: gravity + air strafing.
            self.vel.y -= SV_GRAVITY * dt;
            if self.vel.y < -SV_MAXVELOCITY {
                self.vel.y = -SV_MAXVELOCITY;
            }
            if has_wish {
                accelerate(self, input.wish_dir, AIR_WISH_SPEED, SV_AIRACCELERATE, dt);
            }
            cap_bhop_speed(self);
        }

        // 7. Integrate the position.
        let feet_before = self.pos.y;
        self.pos = self.pos.add(self.vel.scale(dt));

        // 7b. Head: the top of the box stops under a ceiling it rises into
        //     (`HULL-1`; the C tick let a jump go through it).
        if self.hull_pass {
            block_ceiling(
                broadphase,
                &mut self.pos,
                &mut self.vel,
                feet_before,
                self.crouch_height,
            );
        }

        // 8. Walls: slide along vertical faces. It must run before the floor
        //    detection so the position is trimmed before the floor is measured.
        //    A gather that hit the candidate cap is counted (`HULL-2`).
        let mut overflowed = false;
        let blocked = block_walls_checked(
            broadphase,
            &mut self.pos,
            &mut self.vel,
            dt,
            self.crouch_height,
            &mut overflowed,
        );
        if overflowed {
            self.wall_overflows = self.wall_overflows.saturating_add(1);
        }

        // 9. Step-up: only after a wall blocked, and not on the jump tick.
        //    Jumping against a block must not teleport the player on top of it.
        if blocked && !jump_consumed {
            let y_before_step = self.pos.y;
            if try_step_up(
                broadphase,
                &mut self.pos,
                input.wish_dir,
                on_ground_before,
                self.crouch_height,
            ) {
                self.vel.y = 0.0;
                log::step_up(self, self.pos.y - y_before_step);
            }
        }

        // 10. Detect the real floor. A flat floor snaps 0.5 units; a ramp snaps
        //     up to SV_STEPSIZE so the player stays glued going up and down.
        //     The ray is long enough for the fall of this tick, so a thin floor
        //     is not skipped at terminal velocity (`HULL-1`).
        let fall = (feet_before - self.pos.y).max(0.0);
        let floor = detect_floor_swept(
            broadphase,
            self.pos,
            self.crouch_height,
            fall,
            self.hull_pass,
        );
        let on_ramp =
            floor.hit && floor.normal.y < RAMP_NORMAL_Y_MAX && floor.normal.y > RAMP_NORMAL_Y_MIN;
        let snap_dist = if on_ramp { SV_STEPSIZE } else { 0.5 };

        if floor.hit && self.pos.y <= floor.y + snap_dist && self.vel.y <= 0.0 {
            let impact_vel_y = self.vel.y;

            self.pos.y = floor.y;
            self.vel.y = 0.0;
            self.on_ground = true;

            if !on_ground_before {
                log::land(self, impact_vel_y);
            }

            // Jump buffer on landing: jump in this same tick.
            if self.jump_buffer_ticks > 0 {
                log::jump(self, false, true);
                self.vel.y = JUMP_IMPULSE;
                self.on_ground = false;
                self.jump_buffer_ticks = 0;
                jump_consumed = true;
                if has_wish {
                    accelerate(self, input.wish_dir, AIR_WISH_SPEED, SV_AIRACCELERATE, dt);
                }
                cap_bhop_speed(self);
            }
        } else {
            self.on_ground = false;
        }

        // 11. Coyote time: only when the ground was left without jumping.
        if self.on_ground {
            self.coyote_ticks = 0;
        } else if on_ground_before && !jump_consumed {
            self.coyote_ticks = COYOTE_TICKS;
            log::event(log::EventKind::Coyote, self, f32::from(COYOTE_TICKS));
        } else if self.coyote_ticks > 0 {
            self.coyote_ticks -= 1;
        }

        // 12. Ticks-on-ground counter for the bhop window.
        if self.on_ground {
            self.ticks_on_ground = self.ticks_on_ground.saturating_add(1);
        } else {
            self.ticks_on_ground = 0;
        }
    }

    /// Pushes the player out of geometry it was placed inside (finding F-32).
    ///
    /// Not part of [`Self::tick`]: the fourteen golden traces were recorded from
    /// the frozen C tick, which cannot resolve penetration, so this is a separate
    /// entry point that `M-9` calls after a spawn and after a teleport (and the
    /// map tasks on a loaded spawn list).
    ///
    /// Returns `true` when it moved the player. The velocity component into the
    /// face is removed and the ground state comes from a fresh floor probe, so
    /// the next tick starts from a consistent state instead of a stale one.
    pub fn resolve_penetration(&mut self, broadphase: &Broadphase) -> bool {
        let Some(penetration) = resolve_penetration(self.pos, self.crouch_height, broadphase)
        else {
            return false;
        };

        self.pos = self.pos.add(penetration.push);
        let length = penetration.push.length();
        if length > GEOMETRIC_EPSILON {
            let direction = penetration.push.scale(1.0 / length);
            let into = self.vel.dot(direction);
            if into < 0.0 {
                self.vel = self.vel.sub(direction.scale(into));
            }
        }

        self.rest_on_floor(broadphase);
        true
    }

    /// Sets the ground state from a fresh floor probe, snapping the feet to it.
    ///
    /// Step 10 of [`Self::tick`] without the movement: the caller uses it after
    /// moving the player by hand (spawn, teleport, penetration push). The jump
    /// buffer and the coyote window are cleared on landing so that a press made
    /// before the move cannot fire on the next tick.
    fn rest_on_floor(&mut self, broadphase: &Broadphase) {
        let floor = detect_floor_swept(
            broadphase,
            self.pos,
            self.crouch_height,
            0.0,
            self.hull_pass,
        );
        let on_ramp =
            floor.hit && floor.normal.y < RAMP_NORMAL_Y_MAX && floor.normal.y > RAMP_NORMAL_Y_MIN;
        let snap_dist = if on_ramp { SV_STEPSIZE } else { 0.5 };

        if floor.hit && self.pos.y <= floor.y + snap_dist && self.vel.y <= 0.0 {
            self.pos.y = floor.y;
            self.vel.y = 0.0;
            self.on_ground = true;
            self.coyote_ticks = 0;
            self.jump_buffer_ticks = 0;
        } else {
            self.on_ground = false;
        }
    }

    /// Crouch transition with the ceiling check (`phys_crouch_update`).
    fn update_crouch(&mut self, input: &PhysInput, broadphase: &Broadphase) {
        let mut want_crouch = input.crouch;
        let mut new_target = if want_crouch {
            CROUCH_HEIGHT_DUCK
        } else {
            CROUCH_HEIGHT_STAND
        };

        if !same_height(new_target, self.crouch_target) {
            // Standing up is checked before the transition is allowed.
            if same_height(new_target, CROUCH_HEIGHT_STAND)
                && ceiling_blocked(broadphase, self.pos, self.crouch_height)
            {
                new_target = CROUCH_HEIGHT_DUCK;
                want_crouch = true;
            }

            if !same_height(new_target, self.crouch_target) {
                log::event(
                    log::EventKind::Crouch,
                    self,
                    if same_height(new_target, CROUCH_HEIGHT_DUCK) {
                        1.0
                    } else {
                        0.0
                    },
                );
                self.crouch_target = new_target;
                self.crouch_transition = CROUCH_TRANSITION_TICKS;
            }
        }

        if self.crouch_transition > 0 {
            let share =
                1.0 - f32::from(self.crouch_transition) / f32::from(CROUCH_TRANSITION_TICKS);
            self.crouch_height += (self.crouch_target - self.crouch_height) * share;
            self.crouch_transition -= 1;
            if self.crouch_transition == 0 {
                self.crouch_height = self.crouch_target;
            }
        } else {
            self.crouch_height = self.crouch_target;
        }

        self.crouched = want_crouch;
    }
}

/// Compares two crouch targets exactly without a float comparison lint.
///
/// The only values are [`CROUCH_HEIGHT_STAND`] and [`CROUCH_HEIGHT_DUCK`], so
/// comparing the bit patterns is the exact `!=` of the C code.
#[inline]
fn same_height(left: f32, right: f32) -> bool {
    left.to_bits() == right.to_bits()
}

/// Ground friction over XZ with the control speed (`aplicar_friccion`).
#[inline]
fn apply_friction(player: &mut PhysPlayer, dt: f32) {
    let speed = sqrt(player.vel.x * player.vel.x + player.vel.z * player.vel.z);
    if speed < MIN_FRICTION_SPEED {
        player.vel.x = 0.0;
        player.vel.z = 0.0;
        return;
    }

    let control = if speed < SV_STOPSPEED {
        SV_STOPSPEED
    } else {
        speed
    };
    let drop = control * SV_FRICTION * dt;
    let mut new_speed = speed - drop;
    if new_speed < 0.0 {
        new_speed = 0.0;
    }

    let factor = new_speed / speed;
    player.vel.x *= factor;
    player.vel.z *= factor;
}

/// Accelerates towards `wish_speed` along `wish_dir` (`acelerar`).
#[inline]
fn accelerate(player: &mut PhysPlayer, wish_dir: Vec3, wish_speed: f32, accel: f32, dt: f32) {
    let current = player.vel.dot(wish_dir);
    let add_speed = wish_speed - current;
    if add_speed <= 0.0 {
        return;
    }

    let accel_speed = (accel * wish_speed * dt).min(add_speed);
    player.vel = player.vel.add(wish_dir.scale(accel_speed));
}

/// Caps the horizontal speed at [`BHOP_MAX_SPEED`] on every air tick
/// (`cap_velocidad_bhop`).
#[inline]
fn cap_bhop_speed(player: &mut PhysPlayer) {
    let horizontal = sqrt(player.vel.x * player.vel.x + player.vel.z * player.vel.z);
    if horizontal > BHOP_MAX_SPEED {
        let scale = BHOP_MAX_SPEED / horizontal;
        player.vel.x *= scale;
        player.vel.z *= scale;
    }
}
