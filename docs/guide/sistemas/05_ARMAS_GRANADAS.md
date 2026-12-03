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

- Zone: head ≈ 4× body (see `06`), body 1×.
- Distance fall-off.
- Penetration 1–3 depending on weapon and material.
- Armor and helmet modify the damage.
- Damage is applied only on the host; the client receives the result.
- Death and respawn are handled in 8e.
- `calculate(...)` is a pure function: no state, no randomness, no `f64`.

## 5. Recoil and spread (8b-3)

- Fixed, learnable recoil pattern per weapon; precomputed array.
- Spread depends on speed, crouching, shooting state and weapon.
- The first shot is accurate; automatic fire scales.
- No non-reproducible randomness in the authoritative simulation: deterministic
  xorshift32 seeded with `server_tick ^ player_id`.
- The client may display the pattern, but the host validates.

## 6. Reload and switching (8c, 8d)

### 8c — Reload

- States: ready, drawing, reloading, switching.
- Per-weapon timer in **ticks**; the reload is not cancelled by shooting without a
  valid transition.
- Reserve and magazine have limits (transfer never creates ammo).
- The host validates the reload in multiplayer.

### 8d — Inventory and switching

- Slots: primary, secondary, knife, grenades, C4.
- Switching with keys 1–5 and wheel; switch time.
- You cannot shoot while switching.
- The HUD reflects the active weapon and ammo.
- Dropping/picking up weapons (8f) is deferred to v1.1.

## 7. Health, armor and death (8e)

- HP and armor per player.
- Damage from bullet, grenade, fall and C4.
- Death → death state, weapon drop if implemented, respawn per round.
- In multiplayer the host decides the death and communicates it.
- The HUD shows HP/armor; the spectator can follow the dead player.

## 8. Grenades (9a, 9b)

### 9a — Physics

- Parabola with 0.5× gravity (see `06`).
- Bounce with coefficient 0.45.
- Map collision; reuse `ray_triangle`/collision and the broadphase.
- Fixed array of active grenades (16).
- Types: HE, flash, smoke, molotov, incendiary, decoy.
- Fixed `dt = 1/64`; a velocity threshold stops jitter at rest.

### 9b — Effects

- HE: damage in a radius.
- Flash: blindness depending on angle/distance.
- Smoke: volume for 18 s; blocks vision.
- Molotov/incendiary: fire area and damage for 7 s.
- Decoy: sound and distraction for 15 s.
- Effects must be cheap on the 310M; fixed arrays and no massive particles.

## 9. Tests

- Complete weapon table and no absurd values (a test compares the five verified
  rows byte-for-byte with `06`).
- Raycast against wall and player.
- Damage by zone and distance.
- Reproducible recoil (same seed → same direction).
- Reload and switching without inconsistent states.
- Grenades bounce and explode; effects inside budget.
- On the network: shot, reload, switch and grenade are confirmed on the host.
- All of the above run headless in CI (Linux + Windows) and under Miri.

## 10. Related documents

- `06_REFERENCIA_GAME.md` — table and values.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — shot/reload/switch events.
- the task files of `tareas/fase2/` named `8a`…`8e` and `9a`, `9b`.
