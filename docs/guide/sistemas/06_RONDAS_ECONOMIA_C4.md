# 06_RONDAS_ECONOMIA_C4 — Phases, economy, buying and the bomb

> System 10. Tasks: `10a`, `10b`, `10c`.
> Protected values: `06_REFERENCIA_GAME.md`. All logic lives in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`.

---

## 1. Round phases

```text
FREEZE → BUY → ACTIVE → POST → next round
```

- **FREEZE:** players frozen, preparation.
- **BUY:** buying window; you can buy while moving.
- **ACTIVE:** objective, combat, plant/defuse.
- **POST:** result, economy, transition.
- Side swap on the round indicated by `06`.
- The round ends by elimination, bomb, defuse or time.

Exact times are in `06`; they are not duplicated here.

## 2. Victory conditions

- CT eliminates all T.
- T eliminates all CT.
- The bomb explodes.
- The bomb is defused.
- Time runs out without a planted bomb (CT wins).

The host decides the result in multiplayer and communicates it by a reliable event.

## 3. Economy (10b)

- Starting money, maximum, win bonus, scaled loss bonus, weapon kill, knife kill
  and bomb plant: values in `06`.
- Always clamp when giving money.
- The economy resets according to the round rules; no bonuses are invented.
- The host is authoritative; the client shows the confirmed balance.

## 4. Buying

- Only inside the buy zone and during the buy phase.
- Categories: pistols, SMGs, rifles, shotguns, LMGs, equipment (armor, kit,
  grenades).
- You cannot buy without money or slot.
- The purchase is validated on the host; the client cannot grant itself weapons.
- Simple UI over the HUD (7b), no complex menus in v1.

## 5. C4 (10c)

- Plant in bomb site A/B; 3 s.
- 40 s countdown.
- Defuse 10 s without kit, 5 s with kit.
- **Defuse progress is lost if the defuse is interrupted** (decision `D-42`,
  provisional). `06` says "keeps progress if released — decide in 10c"; `10c`
  decides it, and the earlier guide recorded both statements without
  resolving the contradiction. The value is a single constant
  `DEFUSE_KEEPS_PROGRESS: bool = false` so it can be flipped by a decision.
- Explosion damage radius.
- The host validates plant, defuse and explosion.
- The HUD shows the bomb state and timer.

## 6. Round reset

When a round ends:

- Restore HP/armor according to the rules.
- Reset positions to spawns.
- Reset weapons/economy according to the result.
- Clear grenades, C4 and effects.
- Restart timers and phase.
- On the network, the host sends a round-state event; clients do not rebuild the
  economy on their own.

## 7. Tests

- Phase change and timer correct (headless, no real time: ticks are injected).
- Money clamp and scaled bonus.
- Buying blocked outside zone/phase.
- Plant/defuse/explosion and result.
- Complete reset between rounds.
- On the network: every client sees the same phase, score and timer.

## 9. Implementation notes (`10a`)

- `core/src/game/rounds.rs` owns the phase machine, the 64 Hz tick counters
  and the score; it reads no wall clock and allocates nothing.
- `Freeze` lasts 7 s (448 ticks). `Buy` lasts 20 s (1 280 ticks) and is the
  first 20 s of the 1:55 round; `Active` lasts the remaining 95 s (6 080 ticks)
  and a timeout with no planted bomb is `TimeExpired`, won by the CT.
- `POST` lasts 5 s (320 ticks): **TUNING**, because `06` defines no `POST`
  time. Recorded here, not in `06`.
- The reset of players, grenades and the bomb is the `RoundReset` trait; the
  host implements it with the systems that exist, and `NullReset` is the
  documented no-op. The round machine resets its own timers, phase and result.
- The host reports `ct_alive`, `t_alive`, `bomb_exploded` and `bomb_defused`
  each tick and drains the fixed `RoundEvent` queue to send the reliable round
  event. The host remains the authority.

## 10. Implementation notes (`10b`)

- `core/src/game/economy.rs` owns the money of one player (`Economy`, `Copy`: balance and loss
  streak) and the buy rules. Its constants are the `Economy — System 10b` block of `06`:
  `START_MONEY` 800, `MAX_MONEY` 16 000, `WIN_BONUS` 3 250, `WEAPON_KILL_BONUS` 300,
  `KNIFE_KILL_BONUS` 1 500, `PLANT_BONUS` 300 and `LOSS_BONUS`
  `[1 400, 1 900, 2 400, 2 900, 3 400]`; every change clamps to `0..=16 000`, the loss streak
  saturates at index 4 and a round win resets it. No value of `06` is changed.
- **Buying.** `BuyConditions { buy_phase, in_buy_zone, slot_free }` is filled by the host from
  `Rounds::can_buy` (`10a`) and the buy zones of the map (`M-4`). `Economy::validate` checks the
  phase, the zone, the slot and the balance in that order (errors `PhaseClosed`, `OutsideBuyZone`,
  `NoSlot`, `SlotOccupied`, `InsufficientFunds`); `Economy::buy` spends the price and
  `Economy::buy_weapon(&mut Inventory, WeaponId, BuyConditions)` spends and equips through `8d`.
  The client never changes its own balance: `Economy::write_hud` is the host path into `HudState`.
- **Prices.** Weapons read `weapons::table::weapon_price` (the `precio` column of `06`); there is
  no second price table. The `BuyCategory` tabs of `sistemas/06` §4 are pistols, SMGs, rifles,
  shotguns, LMGs and equipment, and `BuyCategory::items` lists them into a fixed array of 11
  rows (`BUY_LIST_MAX`, the size of the rifle tab). The knife and the C4 are not for sale.
- **TUNING (equipment):** `06` defines no price for armour, kit or grenades, so the constants of
  `Equipment` are TUNING values of this task: armour 650, armour + helmet 1 000, defuse kit 400,
  HE 300, flashbang 200, smoke 300, molotov 400, incendiary 600, decoy 50. Recorded here, not in
  `06`. Applying the equipment to the player stays with `8e` (armour/helmet), `10c` (kit) and
  `9a`/`9b` (grenades).
- **Menu.** `app/src/renderer/buy_menu.rs` is the simple panel of `sistemas/06` §4: title with the
  confirmed balance, six tabs, one row per item with its price (`item_line`), the selected row
  and the active tab highlighted in the same shape batch, prices in red when not affordable or
  when buying is closed. It is closed by default and keeps no game state.

## 11. Implementation notes (`10c`)

- `core/src/game/bomb.rs` owns the C4 state machine (`Bomb`, `Copy`: `Carried -> Planted ->
  Exploded/Defused`) and counts 64 Hz ticks; it reads no wall clock and allocates nothing.
- **Values of `06`:** plant 3 s (`PLANT_TICKS` 192) inside bomb site A/B; timer 40 s
  (`BOMB_TIMER_TICKS` 2 560); defuse 10 s without kit (`DEFUSE_TICKS` 640) and 5 s with kit
  (`DEFUSE_KIT_TICKS` 320).
- **Interruption:** `DEFUSE_KEEPS_PROGRESS = false` (`D-42`, provisional under `PD-4`): a
  released, moving, dead or non-CT defuse loses its progress. The plant resets on release,
  movement, death or leaving the site.
- **Host validation:** `validate_plant(team, alive, map, pos)` checks team, alive and site
  (`BombError`: `NotTerrorist`, `Dead`, `OutsideBombSite`); `Bomb::tick(map, BombInput)` only
  advances with the host facts and returns `BombEvents { planted, defused, exploded }`.
  `BombEvents::apply(RoundInput)` sets `bomb_exploded`/`bomb_defused` for `Rounds::tick`
  (`10a`); the explosion wins over a defuse finishing on the same tick. The client decides
  nothing.
- **Reset:** `impl RoundReset for Bomb` resets to `Carried`, so the T team holds the C4 at
  the start of each round.
- **TUNING (explosion):** `06` has no C4 radius or damage. `BOMB_RADIUS` 500 u and
  `BOMB_DAMAGE` 500 are TUNING values recorded here, not in `06`; `Bomb::explosion_damage_to`
  uses `health::explosion_damage` (linear fall-off, `EXPLOSION_ARMOUR_RATIO` 0.50).
- **HUD:** `HudState::read_bomb(&Bomb)` copies `bomb_active`, `bomb_ticks_left`,
  `bomb_defusing` and `bomb_progress` (`0.0..=1.0`); the HUD only reads the confirmed state.
  `main.rs` is outside §7 of `10c`, so the demo loop does not call it yet.

## 8. Related documents

- `06_REFERENCIA_GAME.md` — times, economy and results.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — round events.
- `tareas/fase2/10a_rondas_fases.md`, `tareas/fase2/10b_economia_compra.md`, `tareas/fase2/10c_bomba_c4.md`.
