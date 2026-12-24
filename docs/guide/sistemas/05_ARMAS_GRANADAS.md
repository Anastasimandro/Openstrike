# 05_ARMAS_GRANADAS — Arsenal, combat and grenades

> Systems 8 and 9. Tasks: `8a`, `8b-1`, `8b-2`, `8b-3`, `8c`, `8d`, `8e`,
> `9a`, `9b`. Protected values: `06_REFERENCIA_GAME.md`.
> All of this logic lives in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (safe, deterministic, headless-testable).

---

## 1. Arsenal

`06_REFERENCIA_GAME.md` defines `ArmaID`, `DatosArma` and the verified rows
(Rust: `WeaponId`, `WeaponData`). The complete arsenal is:

- **Pistols (7):** Glock, USP-S, P2000, P250, Five-SeveN, Tec-9, Desert Eagle.
- **SMGs (7):** MAC-10, MP5, MP7, MP9, PP-Bizon, P90, UMP-45.
- **Rifles (11):** AK-47, M4A4, M4A1-S, FAMAS, Galil, AUG, SG553, AWP, SSG08,
  G3SG1, SCAR-20.
- **Shotguns (4):** Nova, XM1014, MAG-7, Sawed-Off.
- **LMGs (2):** M249, Negev.
- **Special:** knife (melee weapon) and C4 (objective equipment, not a weapon).
- **Grenades (6):** HE, flash, smoke, molotov, incendiary, decoy.

In total: **31 firearms + knife = 32 weapons**; the C4 does not count as a weapon.
None is removed. The difference with the "30 weapons" figure of the original scope
is recorded in `07_DECISIONES.md` (D-31). The enum has 33 entries before the
`COUNT` sentinel (32 weapons + the C4).

Unverified rows are checked against public data and marked `// TUNING`.

## 2. Data per weapon

Each weapon has: name, price, fire rate, head/body damage, penetration, magazine,
reserve, speed multiplier and type. The table is a single `const` array
`WEAPONS: [WeaponData; WeaponId::COUNT]` in `weapons/table.rs`; nobody else
duplicates values. Lookup by id is bounds-checked (`weapon_data(id)` returns
`Option` or clamps, never indexes out of range).

## 3. Shooting and raycast (8b-1)

- The shot leaves from the player's camera.
- Raycast against geometry and players; reuse `ray_triangle` and the broadphase.
- Return impact point and normal.
- No damage in 8b-1; visualisation/diagnostics only.
- The host is authoritative in multiplayer; the client may predict effects.

## 4. Damage (8b-2)

- `weapons::damage::calculate(weapon, zone, distance, armour, helmet) -> DamageResult`
  is a pure function: no state, no randomness, no `f64`, no allocation.
- **Zone.** Head is the `head_damage` row of `06`, body is `body_damage`, and
  legs are `LEG_DAMAGE_SCALE` 0.75 of the body value. No extra head multiplier
  is applied: the table already holds the "≈ 4× body" value of `06`
  (AK-47 143/36, M4A4 131/33, AWP 459/115). The knife has 40/40, so it has no
  head bonus.
- **Distance.** The category gives a range modifier, applied once per
  `FALLOFF_DISTANCE` 500 u as `modifier ^ (distance / 500)`: pistol 0.85,
  SMG 0.84, rifle 0.97, shotgun 0.70, LMG 0.97. At 0 u the factor is 1.0, so
  the table numbers are the point-blank values. Knife and C4 do not fall off
  (1.0).
- **Penetration and armour.** The `penetracion` column of `06` sets the
  fraction that reaches the health (`armour_ratio`): 1 → 0.50, 2 → 0.70,
  3 (or more) → 0.85. That damage is absorbed by the armour at
  `ARMOUR_COST_SCALE` 0.5 armour points per absorbed point of damage. Armour
  of 0 protects nothing, and a head hit is protected only when the helmet is
  worn (without it, the full head damage goes through). A hit the armour cannot
  pay for absorbs 2 points of damage per point of armour, the rest reaches the
  health, and the result sets `armour_broken`.
- **Rounding.** The HP damage is rounded to an integer and never negative; the
  armour cost is rounded up, so a hit never spends less armour than it
  absorbed. `DamageResult` carries `damage`, `armour_used`, `absorbed`, `zone`,
  `hit_armour` and `armour_broken`; `8e` applies them.
- The fall-off, penetration and armour figures are TUNING values: `06` fixes the
  base damage and leaves these curves to `8b-2`. No value of `06` changes.
- Wall penetration (shooting through map geometry) is not in v1.
- Damage is applied only on the host; the client receives the result.
- Death and respawn are handled in 8e.

## 5. Recoil and spread (8b-3)

- `weapons::recoil` in `crates/openstrike-core`. Module of `02_TAREAS.md` `8b-3`.
- **Pattern.** `RecoilPattern` holds `RECOIL_PATTERN_MAX` 30 yaw and pitch
  **increments** in degrees. `step(k)` returns the total offset of shot `k` of a
  burst (the sum of the increments `0..=k`), so the first shot is accurate
  (step 0 is zero) and the burst climbs. A step past the pattern keeps the last
  one, so a long burst never reads out of the array. The AK-47, the M4A4, the
  Desert Eagle, the sniper rifles (AWP, SSG 08, G3SG1, SCAR-20) and the LMGs
  (M249, Negev) have their own learnable pattern; the other weapons use the one
  of their category (`PISTOL`, `SMG`, `SHOTGUN`, `M4A4` for a rifle); the knife
  and the C4 have none (`NO_RECOIL`). Angles follow `core::math`: positive yaw
  kicks right and positive pitch kicks up.
- **Spread** (`spread_degrees(weapon, speed, airborne, crouched, shots)`): base
  spread of the category (pistol 0.20°, SMG 0.35°, rifle 0.10°, shotgun 1.00°,
  LMG 0.30°, knife and C4 0°), plus `SPREAD_SPEED_SCALE` 2.5° scaled by
  `speed / SPEED_SPREAD_REFERENCE` (250 u/s, `SPEED_RUN` of `06`, clamped to
  `0..=1`), plus `SPREAD_PER_SHOT` 0.25° per earlier shot capped at
  `SPREAD_BURST_MAX` 1.5°. In the air it adds `SPREAD_AIR` 5° plus the full
  speed term; crouching multiplies the whole cone by `SPREAD_CROUCH_SCALE` 0.75,
  so it always lowers it. The result is clamped to `SPREAD_MAX` 12° and a
  non-finite or negative speed counts as 0.
- **Shot.** `shot_direction(weapon, aim, shot_index, speed, airborne, crouched,
  seed)` returns the final unit direction: the aim converted to yaw and pitch,
  plus the pattern step, plus a cone drawn from `xorshift32` on
  `seed ^ shot_index`, with the pitch clamped to `PITCH_LIMIT_DEG` 89° so the
  yaw stays defined. The same arguments give the same bits; there is no `rand`
  crate, no `f64`, no allocation and no `unsafe`.
- **Seed.** `recoil_seed(server_tick, player_id)` mixes `server_tick ^
  player_id` through an integer finaliser. Two players shooting in the same
  tick get different cones; the client may display the pattern, but the host
  validates the shot.
- **Recovery.** `Recoil` (seed, burst, idle ticks) is the state of one player:
  `tick()` once per simulation tick, `shot(...)` on the trigger. After
  `BURST_RESET_TICKS` 32 ticks (0.5 s) without a shot the burst restarts and the
  next first shot is accurate again.
- The pattern, the base spread and the scale factors are TUNING values: `06`
  has no recoil column and leaves the curve to `8b-3`. No value of `06`
  changes.
- Tests: `core/tests/recoil.rs` (11), unit tests in `recoil.rs` (5) and the
  `H-19` hash of 1,000 shots, which CI compares on Linux and Windows.

## 6. Reload and switching (8c, 8d)

### 8c — Reload (implemented)

- `weapons::reload` in `crates/openstrike-core`. Module of `02_TAREAS.md` `8c`.
- **States.** `WeaponState`: `Ready`, `Drawing`, `Reloading`, `Switching`, with
  `label()`, `can_fire()` and `is_busy()`. Only `Ready` fires: the shot path asks
  `Reload::can_fire` or calls `Reload::consume_round`, which returns false (and
  spends no round) in every other phase, so the state itself is the rule.
- **Ticks.** Every phase counts simulation ticks at 64 Hz; nothing reads a
  clock. `Reload::tick` advances one tick: the reload fills the magazine at the
  end of `RELOAD_TICKS[weapon]`, a switch tries the pending weapon after
  `SWITCH_TICKS` and then draws it for `DRAW_TICKS`, and the draw returns to
  `Ready`.
- **Ammo.** The reserve is the only source. `Reload::start` needs `Ready`, a
  magazine below its capacity and a reserve above 0; it returns false
  otherwise, which is also the host check of `13d-2`. The transfer moves
  `min(missing, reserve)` rounds, so a reload never creates ammo and never
  passes the `cargador` of `06`.
- **Cancellation.** Only `Reload::cancel` cancels, and `8d`/`8e` call it on a
  weapon switch or a death. The phase becomes `Ready`, the rounds stay where
  they were (an unfinished reload transfers nothing) and the respawn of `8e`
  decides the ammo of the next life.
- **Switching.** `Reload::switch_to(weapon)` is what `8d` will drive: it cancels
  a running reload, spends `SWITCH_TICKS`, equips the weapon with its own row
  and draws it. The slots, the keys and the ownership stay with `8d`.
- **Timings (TUNING).** `RELOAD_TICKS` holds one value per weapon in ticks
  (2.2 s pistols … 3.7 s AWP, 5.7 s LMGs; knife and C4 at 0), `DRAW_TICKS` 12
  (0.19 s) and `SWITCH_TICKS` 26 (0.41 s). `06` has no reload column, so these
  are TUNING values of this task; no value of `06` changes.
- **Tests.** `core/tests/reload.rs` (12) and 5 unit tests in `reload.rs`, plus a
  1,000-reload allocation check.
- The host validates the reload in multiplayer (`13d-2`); the network state
  carried by `13b-3` reads the getters `state`, `weapon`, `magazine`, `reserve`
  and `ticks_left`.

### 8d — Inventory and switching (implemented)

- `weapons::inventory` in `crates/openstrike-core`. Module of `02_TAREAS.md` `8d`.
- **Slots.** `Slot`: `Primary`, `Secondary`, `Knife`, `Grenades`, `C4`, in the key order 1–5;
  `key()` gives the number, `label()` the name and `from_index` the checked form of an index
  that comes from the keyboard or the network. There are `SLOT_COUNT` 5 of them.
- **Ownership.** `Slot::accepts(weapon)` reads the category of the row of `06` and nothing
  else: the primary takes an SMG, a rifle, a shotgun or an LMG, the secondary a pistol, the
  knife the knife and the C4 the C4. The grenade slot accepts no `WeaponId`, because grenades
  are not in the table (`9a`), so an empty slot equips nothing and no weapon is invented.
- **Ammo per weapon.** Every owned slot keeps its own `Reload` state of `8c`, so the magazine,
  the reserve and the phase of a weapon are exactly as the player left them. The module
  switches the active state instead of calling `Reload::switch_to`, which would re-equip the
  weapon with the full row of `06` and lose that ammo.
- **Transition.** A switch spends `SWITCH_DRAW_TICKS` = `SWITCH_TICKS` 26 + `DRAW_TICKS` 12 =
  38 ticks (0.59 s). `can_fire`, `consume_round` and `start_reload` refuse the weapon during
  it, so the inventory itself is the rule that no shot leaves the barrel mid-switch. A switch
  cancels the reload of the weapon left behind (`Reload::cancel`) and transfers nothing.
- **Wheel.** `cycle(forward)` moves to the next or previous owned slot, skips the empty ones
  and wraps around.
- **Host API.** `validate_switch(slot)` is the host check of a switch (the slot owns a weapon
  and is not the one in hand), `equip(slot, weapon)` refuses a weapon of the wrong category
  and `remove(slot)` drops one for `10b` and `8e`. `13d-2` builds on them.
- **HUD.** `write_hud(&mut HudState)` is the only place that fills the weapon text and the two
  ammo numbers of `7b`; an empty hand clears them, so no stale weapon is drawn.
- **Game loop.** `main.rs` maps keys 1–5 (`InputState::take_slot_request`) and the mouse wheel
  (`Event::MouseWheel` → `cycle`) to the switches and feeds the HUD from the inventory. Its
  starting loadout (AK-47, Glock-18, knife) is a TUNING placeholder of the demo loop, not a
  value of `06`; `10b` replaces it with the real buy list.
- **Tests.** `core/tests/inventory.rs` (10) and 9 unit tests in `inventory.rs`, plus a
  1 000-switch allocation check.
- Dropping and picking up weapons (8f) are deferred to v1.1 and are not implemented here.

## 7. Health, armor and death (8e)

### 8e — Health, death and respawn (implemented)

- `game::health` in `crates/openstrike-core`. Module of `02_TAREAS.md` `8e`.
- **State.** `Health` is four bytes of `Copy` state: `hp`, `armour`, `helmet`
  and `dead`. `Health::new()` is a full bar with no armour, `with_armour(armour,
  helmet)` clamps the armour to `ARMOUR_MAX` and refuses a helmet without
  armour, and `full()` is the 100/100 base value of the card.
- **Damage.** `apply_damage(&mut DamageResult) -> bool` spends the `armour_used`
  that `8b-2` charged, subtracts `damage` from the HP, saturates both at zero
  and returns `true` on the tick the HP reaches 0. A hit on a corpse changes
  nothing and returns `false`, so the death is reported once; `take_damage(u16)`
  is the same call for a raw number. `apply_damage_with_hud` also writes the two
  HUD bars and starts the red flash of `7b`.
- **Death.** `is_dead()`/`is_alive()` are the API of the spectator (`15`), and
  `can_move()`, `can_fire()` and `can_buy()` answer `false` from the death on.
  There is no respawn timer here: `10a` decides when the round respawns.
- **Armour and helmet.** The armour rule stays the only owner, `8b-2`: this
  module subtracts what the damage rule charged. The helmet protects the head
  only while armour is left, so the last point of armour takes the helmet away.
- **Fall (TUNING).** `fall_damage(speed)` hurts nothing up to `FALL_SAFE_SPEED`
  580 u/s, grows linearly to 100 points over `FALL_DAMAGE_SPAN` 400 u/s
  (980 u/s = 100) and stops there; a fall ignores armour. `06` has no fall
  formula, so these are TUNING values. The physics does not call it yet: the
  fall speed reaches `M-6` through `13b-2`.
- **Explosion (TUNING).** `explosion_damage(distance, radius, max_damage,
  armour)` is the function `9b` (HE) and `10c` (C4) call: `max_damage` at the
  centre, a linear fall-off to 0 at `radius`, and armour that keeps
  `EXPLOSION_ARMOUR_RATIO` 0.50 of it and spends `ARMOUR_COST_SCALE` points per
  absorbed point. `06` fixes the radius and the damage of the grenades, not
  this curve.
- **Respawn.** `respawn(&Map, team, index)` uses `spawns_ct`/`spawns_t` of `M-4`
  and restores `HEALTH_MAX` 100 HP with `SPAWN_ARMOUR` 0 and
  `SPAWN_HELMET` false, because armour is bought (`10b`).
  `respawn_with(map, team, index, armour, helmet)` is the same call with an
  explicit kit, which `10a` uses when a round restores the armour. An index the
  map does not define returns `None` and leaves the state untouched, so a
  missing spawn never teleports a player to the origin.
- **HUD.** `write_hud(&mut HudState)` is the only writer of `hp`/`hp_max` and
  `armour`/`armour_max`; the scales are always `HEALTH_MAX` and `ARMOUR_MAX`.
- **Authority.** Only the host applies damage; the client reads the confirmed
  `hp` of the snapshot of `13b-3` (`sistemas/05` §4). The module holds no clock
  and no randomness, so both sides get the same bits, and it allocates nothing.
- **Tests.** `core/tests/health.rs` (8) and 8 unit tests in `health.rs`, plus a
  1 000-hit allocation check.

## 8. Grenades (9a, 9b)

### 9a — Physics (implemented)

- `game::grenades` in `crates/openstrike-core`. Module of `02_TAREAS.md` `9a`.
- **Step.** `Grenade::tick` runs one tick at 64 Hz (`TICK_DT`, never a frame delta):
  `vel.y -= SV_GRAVITY · GRAVITY_SCALE · dt` with `GRAVITY_SCALE` 0.5, then the
  segment of the tick is swept with `collision::closest_hit` (the broadphase of
  `M-5`). On a hit the position does **not** move — the position change of `06`
  is only the `else` branch — and the velocity is reflected on the face normal
  and scaled by `BOUNCE_COEFFICIENT` 0.45. Because the query is a sweep and not
  a point test, a grenade at 6 000 u/s cannot cross a thin wall or the floor.
- **Rest.** A walkable hit (`normal.y >= WALKABLE_NORMAL_Y_MIN`) that leaves a
  speed below `REST_SPEED` 30 u/s sets `GrenadeState::Resting` and zeroes the
  velocity; a resting grenade does not integrate any more, so it cannot
  vibrate on the half-gravity step.
- **Types.** `GrenadeKind` is the six rows of `06` in its order (HE, flash,
  smoke, molotov, incendiary, decoy); `duration_seconds()` is the `duracion_s`
  column (0/3/18/7/7/15) and `duration_ticks()` the same at 64 Hz.
- **Table.** `Grenades` is `[Option<Grenade>; 16]` plus `live`, `thrown` and
  `rejected`. A full table **rejects** the 17th throw and counts it: recycling
  would take a live grenade away from the player who threw it. `remove` frees a
  slot for `9b` and `clear` is the round reset of `10a`.
- **Throw.** `throw_from_camera(kind, eye, aim)` starts the grenade
  `THROW_FORWARD_OFFSET` 16 u along the aim at `THROW_SPEED` 750 u/s, so the
  player box cannot hold it; `unit_aim` turns a zero or non-finite aim into
  straight down.
- **Timer and fuse.** `timer_ticks` starts at `duration_ticks()` and counts
  down; it is the effect lifetime of `06` that `9b` reads. `06` has **no fuse
  row** and gives the HE `duracion_s = 0`, so `9a` implements no fuse: when the
  effect starts stays with `9b`.
- **TUNING.** `REST_SPEED` 30 u/s, `THROW_SPEED` 750 u/s and
  `THROW_FORWARD_OFFSET` 16 u: `06` has no rest threshold and no throw speed.
  No value of `06` changes.
- **Tests.** `core/tests/grenades_physics.rs` (10, including the `H-19` hash
  `1_030_839_618_050_519_675` of 512 ticks and 16 grenades × 1 000 ticks at
  0 allocations) and 8 unit tests in `grenades.rs`.

### 9b — Effects (implemented)

- `game::grenade_effects` in `crates/openstrike-core`. Module of `02_TAREAS.md` `9b`.
- **Values of `06`.** `HE_RADIUS` 350 / `HE_MAX_DAMAGE` 98; `FLASH_RADIUS` 500 /
  `FLASH_DURATION_TICKS` 192 (3 s); `SMOKE_RADIUS` 144 / `SMOKE_DURATION_TICKS` 1 152 (18 s);
  `FIRE_RADIUS` 120 / `FIRE_MAX_DAMAGE` 40 / `FIRE_DURATION_TICKS` 448 (7 s);
  `DECOY_DURATION_TICKS` 960 (15 s). No value of `06` changes.
- **HE.** `he_damage(origin, target, armour)` measures the distance and calls
  `health::explosion_damage`: linear fall-off of the 98 points to 0 at 350 u, armour at
  `EXPLOSION_ARMOUR_RATIO` 0.50 and spent at `ARMOUR_COST_SCALE` 0.5, the curve of `8e`. A full
  bar survives one centre blast with 2 HP and dies on the second, or on a weaker hit first.
  `fire_damage` uses the same curve with 120 u / 40 points.
- **Flash.** `flash_strength(origin, viewer_pos, view_dir)` is the cosine between the view
  direction and the direction to the flash (clamped to 0..=1, so looking away blinds nobody)
  times `1 - distance / 500`; a flash at the viewer's own position is full strength and one
  at or past the radius blinds nobody. `flash_ticks(strength)` scales the 192 ticks and never
  exceeds them. `GrenadeEffects::flash` stores one `Blindness` per viewer (the stronger of two
  flashes wins) whose `alpha()` fades linearly to 0 and whose entry disappears at the end.
- **Smoke.** `Smoke` lives 18 s and `blocks_vision(from, to)` is true when any smoke sphere
  touches the segment (closest point by clamped projection, squared distance, no square root
  and no map raycast: the cheap rule the card allows in v1).
- **Fire.** `Fire` lives 7 s and pulses one tick every `FIRE_DAMAGE_INTERVAL_TICKS` 64 (one per
  second, 7 pulses per lifetime): `pulsing()` marks the pulse tick and `damage_to(target,
  armour)` returns the `DamageResult` of the area. Standing at the centre of a fire kills a
  full bar.
- **Decoy.** `Decoy` lives 15 s, `audible_at(listener)` is true within `DECOY_RADIUS` 1 024 u,
  pulses every `DECOY_SOUND_INTERVAL_TICKS` 16 ticks and `decoy_pulse(listener)` gives the
  origin of the first pulsing decoy the listener hears for the audio host (`17`).
- **Tables.** `GrenadeEffects` is four fixed arrays of `SMOKE_SLOTS`/`FIRE_SLOTS`/`DECOY_SLOTS`/
  `BLIND_SLOTS` 16 (`Copy`, no allocation) plus `rejected`. A full table or a non-finite origin
  refuses the entry and counts it in `rejected_count`; `activate(kind, origin)` starts the
  timed kind (smoke, molotov/incendiary, decoy) and returns `None` for HE and flash, which are
  instant and handled by the pure helpers. `tick` advances every entry and drops the expired
  ones.
- **Authority and fuse.** The host decides when a grenade detonates and applies the resulting
  damage (`06` has no fuse row; see the Result of `9a`). The client reads the host results.
- **Visuals.** `app/src/renderer/effects.rs`: `Effects::draw` projects one translucent square
  per active smoke, fire and decoy with the camera and draws the full-screen white overlay of
  the blindness; everything shares one `7a-2` batch (one draw call), no particles, no new
  shader, no post-processing.
- **TUNING.** `FIRE_DAMAGE_INTERVAL_TICKS` 64, `DECOY_RADIUS` 1 024 u and
  `DECOY_SOUND_INTERVAL_TICKS` 16: `06` gives no fire rate and a decoy radius of 0. Recorded
  here; no value of `06` changes.
- **Tests.** `core/tests/grenade_effects.rs` (7, including 1 000 ticks at 0 allocations), 3
  unit tests in `grenade_effects.rs` and 3 in `renderer/effects.rs`. `main.rs` and
  `gl_smoke.rs` are outside the file list of the card, so the loop does not feed the table yet
  and the GL smoke test was not extended.

## 9. Tests

- Complete weapon table and no absurd values (a test compares the five verified
  rows byte-for-byte with `06`).
- Raycast against wall and player.
- Damage by zone and distance, armour and helmet, the armour that runs out,
  the unusable input and 1 000 hits with no allocation (`core/tests/damage.rs`).
- Reproducible recoil (same seed → same direction).
- Reload and switching without inconsistent states.
- Grenades bounce and explode; effects inside budget.
- On the network: shot, reload, switch and grenade are confirmed on the host.
- All of the above run headless in CI (Linux + Windows) and under Miri.

## 10. Related documents

- `06_REFERENCIA_GAME.md` — table and values.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — shot/reload/switch events.
- the task files of `tareas/fase2/` named `8a`…`8e` and `9a`, `9b`.
