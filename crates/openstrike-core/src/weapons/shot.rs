//! One shot, from the trigger to the health of the player it hits.
//!
//! It joins the pieces of `8a`–`8e`: the recoil of `8b-3`, the trace of `8b-1`,
//! the damage of `8b-2` and the health of `8e`. It allocates nothing.
//!
//! The constants of this module are TUNING placeholders, not values of `06`.

use crate::game::Health;
use crate::math::Vec3;
use crate::net::interpolate::REMOTE_RENDER_DELAY_MS;
use crate::physics::Broadphase;
use crate::types::TICK_RATE;
use crate::weapons::damage::{calculate, DamageResult, HitZone};
use crate::weapons::recoil::{direction_of, Recoil};
use crate::weapons::{raycast_bullet, weapon_data, PlayerBox, RaycastHit, RaycastKind};
use crate::weapons::{WeaponCategory, WeaponId};

/// Reach of a bullet, in units.
pub const SHOT_RANGE: f32 = 8192.0;
/// Reach of the knife, in units.
pub const KNIFE_RANGE: f32 = 64.0;
/// Ticks a dead player waits before it comes back (3 s at 64 Hz).
pub const RESPAWN_TICKS: u32 = 192;
/// A hit at or above this fraction of the box height is a head shot.
const HEAD_FRACTION: f32 = 0.8;
/// A hit below this fraction of the box height is a leg shot.
const LEG_FRACTION: f32 = 0.4;

/// The player a shot reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerHit {
    /// Id of the [`PlayerBox`] that was hit.
    pub id: u32,
    /// Body zone.
    pub zone: HitZone,
    /// Distance from the muzzle, in units.
    pub distance: f32,
}

/// Where the body and the aim of the shooter are.
#[derive(Clone, Copy, Debug)]
pub struct Shooter {
    /// Id that the trace ignores, so a player never hits itself.
    pub id: u32,
    /// Eye position.
    pub eye: Vec3,
    /// View yaw in degrees.
    pub yaw: f32,
    /// View pitch in degrees.
    pub pitch: f32,
    /// Horizontal speed in units per second.
    pub speed: f32,
    /// Feet off the ground.
    pub airborne: bool,
    /// Crouched.
    pub crouched: bool,
}

/// Body zone of a hit at height `y` on `target`.
fn zone_of(target: &PlayerBox, y: f32) -> HitZone {
    let fraction = (y - target.feet.y) / target.height();
    if fraction >= HEAD_FRACTION {
        HitZone::Head
    } else if fraction < LEG_FRACTION {
        HitZone::Legs
    } else {
        HitZone::Body
    }
}

/// Fires one shot and returns the player it hit, if any; a wall stops it.
///
/// Advances `recoil`, so call it once per accepted shot.
pub fn fire(
    weapon: WeaponId,
    shooter: &Shooter,
    recoil: &mut Recoil,
    broadphase: &Broadphase,
    targets: &[PlayerBox],
) -> Option<PlayerHit> {
    let aim = direction_of(shooter.yaw, shooter.pitch);
    let (direction, range) = if weapon_data(weapon).category == WeaponCategory::Knife {
        (aim, KNIFE_RANGE)
    } else {
        let direction = recoil.shot_stance(
            weapon,
            aim,
            shooter.speed,
            shooter.airborne,
            shooter.crouched,
        );
        (direction, SHOT_RANGE)
    };
    let mut hit = RaycastHit {
        kind: RaycastKind::Map,
        entity: 0,
        point: Vec3::ZERO,
        normal: Vec3::ZERO,
        distance: 0.0,
        triangle: 0,
    };
    if !raycast_bullet(
        broadphase,
        targets,
        shooter.eye,
        direction,
        range,
        shooter.id,
        &mut hit,
    ) || hit.kind != RaycastKind::Player
    {
        return None;
    }
    let target = targets.iter().find(|target| target.id == hit.entity)?;
    Some(PlayerHit {
        id: hit.entity,
        zone: zone_of(target, hit.point.y),
        distance: hit.distance,
    })
}

/// Takes the damage of `hit` from the health and armour of the victim.
pub fn apply_hit(health: &mut Health, weapon: WeaponId, hit: &PlayerHit) -> DamageResult {
    let damage = calculate(
        weapon,
        hit.zone,
        hit.distance,
        health.armour(),
        health.has_helmet(),
    );
    let _ = health.apply_damage(&damage);
    damage
}

/// The dummy of the offline match: it stands still, takes damage and comes
/// back [`RESPAWN_TICKS`] after it dies.
#[derive(Clone, Copy, Debug)]
pub struct PracticeTarget {
    /// Feet position.
    pub feet: Vec3,
    /// Health of the dummy.
    pub health: Health,
    dead_ticks: u32,
}

impl PracticeTarget {
    /// A dummy at full health standing at `feet`.
    #[must_use]
    pub const fn new(feet: Vec3) -> Self {
        Self {
            feet,
            health: Health::new(),
            dead_ticks: 0,
        }
    }

    /// Counts the respawn down.
    pub const fn tick(&mut self) {
        if self.health.is_alive() {
            return;
        }
        self.dead_ticks += 1;
        if self.dead_ticks >= RESPAWN_TICKS {
            *self = Self::new(self.feet);
        }
    }

    /// Fires one shot at the dummy; returns the damage when it hits.
    pub fn take_shot(
        &mut self,
        weapon: WeaponId,
        shooter: &Shooter,
        recoil: &mut Recoil,
        broadphase: &Broadphase,
    ) -> Option<DamageResult> {
        let targets = [PlayerBox::new(shooter.id + 1, self.feet, false)];
        let live = usize::from(self.health.is_alive());
        let hit = fire(weapon, shooter, recoil, broadphase, &targets[..live])?;
        Some(apply_hit(&mut self.health, weapon, &hit))
    }
}

/// Ticks of past positions the host keeps per player (0.5 s).
pub const REWIND_HISTORY_TICKS: usize = 32;
/// Longest rewind: 250 ms. A slower connection has to lead its targets, so
/// nobody is hit long after reaching cover.
pub const REWIND_MAX_TICKS: u32 = 16;

/// How far back the targets of a remote shooter are placed: its round trip
/// plus the delay it draws the others with.
#[must_use]
pub fn rewind_ticks(round_trip_ms: u32) -> u32 {
    let delay = REMOTE_RENDER_DELAY_MS.saturating_add(round_trip_ms);
    (delay.saturating_mul(TICK_RATE) / 1000).min(REWIND_MAX_TICKS)
}

/// Where one player was during the last [`REWIND_HISTORY_TICKS`] host ticks.
#[derive(Clone, Copy, Debug)]
pub struct PositionTrail {
    samples: [(Vec3, bool); REWIND_HISTORY_TICKS],
    next: usize,
    len: usize,
}

impl Default for PositionTrail {
    fn default() -> Self {
        Self::new()
    }
}

impl PositionTrail {
    /// An empty trail.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            samples: [(Vec3::ZERO, false); REWIND_HISTORY_TICKS],
            next: 0,
            len: 0,
        }
    }

    /// Forgets the past, for a player that has just (re)appeared.
    pub const fn clear(&mut self) {
        self.next = 0;
        self.len = 0;
    }

    /// Adds the feet position and stance of the current tick.
    pub fn push(&mut self, feet: Vec3, crouched: bool) {
        self.samples[self.next] = (feet, crouched);
        self.next = (self.next + 1) % REWIND_HISTORY_TICKS;
        self.len = (self.len + 1).min(REWIND_HISTORY_TICKS);
    }

    /// Position and stance `ticks` before the newest sample, or the oldest one
    /// kept; `None` when empty.
    #[must_use]
    pub fn ago(&self, ticks: u32) -> Option<(Vec3, bool)> {
        let back = usize::try_from(ticks)
            .unwrap_or(usize::MAX)
            .min(self.len.checked_sub(1)?);
        let index = (self.next + REWIND_HISTORY_TICKS - 1 - back) % REWIND_HISTORY_TICKS;
        self.samples.get(index).copied()
    }
}

/// The trigger of the local player: a semi-automatic weapon fires once per
/// press.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trigger {
    spent: bool,
}

impl Trigger {
    /// Whether `weapon` may try to fire this tick. Releasing resets it.
    pub const fn pull(&mut self, held: bool, weapon: WeaponId) -> bool {
        if !held {
            self.spent = false;
        }
        held && (weapon.is_automatic() || !self.spent)
    }

    /// Records that a shot left the weapon during this press.
    pub const fn fired(&mut self) {
        self.spent = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Map;

    const SKY: f32 = 5000.0;

    fn room() -> Box<Map> {
        Map::from_json_bytes(include_bytes!("../../../../assets/maps/sala_prueba.json"))
            .expect("test room")
    }

    #[test]
    fn a_pistol_fires_once_per_press_and_a_rifle_keeps_firing() {
        for (weapon, again) in [(WeaponId::Glock, false), (WeaponId::Ak47, true)] {
            let mut trigger = Trigger::default();
            assert!(trigger.pull(true, weapon));
            trigger.fired();
            assert_eq!(trigger.pull(true, weapon), again);
            assert!(!trigger.pull(false, weapon));
            assert!(trigger.pull(true, weapon));
        }
    }

    #[test]
    fn a_trail_gives_the_past_and_the_rewind_is_capped() {
        let mut trail = PositionTrail::new();
        assert!(trail.ago(0).is_none());
        for step in 0..40_u8 {
            trail.push(Vec3::new(f32::from(step), 0.0, 0.0), false);
        }
        assert_eq!(trail.ago(0).map(|s| s.0.x), Some(39.0));
        assert_eq!(trail.ago(10).map(|s| s.0.x), Some(29.0));
        assert_eq!(trail.ago(1000).map(|s| s.0.x), Some(8.0));
        trail.clear();
        assert!(trail.ago(0).is_none());
        assert_eq!(rewind_ticks(0), 6);
        assert_eq!(rewind_ticks(50), 9);
        assert_eq!(rewind_ticks(5000), REWIND_MAX_TICKS);
    }

    fn shooter(pitch: f32) -> Shooter {
        Shooter {
            id: 0,
            eye: Vec3::new(0.0, SKY + 64.0, 0.0),
            yaw: 0.0,
            pitch,
            speed: 0.0,
            airborne: false,
            crouched: false,
        }
    }

    fn shoot(weapon: WeaponId, pitch: f32, distance: f32) -> Option<PlayerHit> {
        let targets = [PlayerBox::new(1, Vec3::new(0.0, SKY, -distance), false)];
        let mut recoil = Recoil::new(1, 0);
        fire(
            weapon,
            &shooter(pitch),
            &mut recoil,
            &Broadphase::build(&room()),
            &targets,
        )
    }

    #[test]
    fn a_level_shot_hits_and_hurts() {
        let hit = shoot(WeaponId::Ak47, -12.0, 100.0).expect("hit");
        assert_eq!(hit.id, 1);
        let mut health = Health::new();
        let damage = apply_hit(&mut health, WeaponId::Ak47, &hit);
        assert!(damage.damage > 0);
        assert!(health.hp() < 100);
    }

    #[test]
    fn a_shot_away_from_the_target_misses() {
        assert_eq!(shoot(WeaponId::Ak47, 60.0, 100.0), None);
    }

    #[test]
    fn the_knife_only_reaches_close() {
        assert!(shoot(WeaponId::Knife, -20.0, 40.0).is_some());
        assert_eq!(shoot(WeaponId::Knife, -5.0, 200.0), None);
    }

    #[test]
    fn the_dummy_dies_and_comes_back() {
        let room = Broadphase::build(&room());
        let mut dummy = PracticeTarget::new(Vec3::new(0.0, SKY, -100.0));
        let mut recoil = Recoil::new(1, 0);
        for _ in 0..20 {
            recoil.reseed(1, 0);
            let _ = dummy.take_shot(WeaponId::Ak47, &shooter(-12.0), &mut recoil, &room);
        }
        assert!(!dummy.health.is_alive());
        for _ in 0..RESPAWN_TICKS {
            dummy.tick();
        }
        assert_eq!(dummy.health.hp(), 100);
    }

    #[test]
    fn zones_follow_the_height() {
        let target = PlayerBox::new(1, Vec3::ZERO, false);
        let height = target.height();
        assert_eq!(zone_of(&target, height * 0.9), HitZone::Head);
        assert_eq!(zone_of(&target, height * 0.6), HitZone::Body);
        assert_eq!(zone_of(&target, height * 0.1), HitZone::Legs);
    }
}
