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

## 8. Related documents

- `06_REFERENCIA_GAME.md` — times, economy and results.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — round events.
- `tareas/fase2/10a_rondas_fases.md`, `tareas/fase2/10b_economia_compra.md`, `tareas/fase2/10c_bomba_c4.md`.
