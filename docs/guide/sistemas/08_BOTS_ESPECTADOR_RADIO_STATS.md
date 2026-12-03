# 08_BOTS_ESPECTADOR_RADIO_STATS — Bots, spectator, radio and statistics

> Systems 15–18. Tasks: `15`, `16a`, `16b-1/2/3`, `16c`, `17`, `18`.
> Bot logic, spectator logic and stats live in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (safe, deterministic,
> headless-testable); only drawing and input live in `C:\Users\A\Proyectos\Openstrike\crates\openstrike`.

---

## 1. Bots: navigation (16a)

- Use the existing `waypoints::nearest` and `waypoints::find_path`.
- A* only when the target changes, not every tick.
- The bot follows the path with a simple movement controller.
- If there is no path, choose another waypoint or wait; do not block the server.
- Waypoints must be connected in both directions.
- Each bot owns its A* work area (fixed-size struct) — no shared static state.

## 2. Bots: vision (16b-1)

- View cone + distance + line-of-sight raycast.
- No seeing through walls.
- Brief memory of the last contact.
- Difficulty affects reaction and accuracy, not the legality of the information.
- Do not use privileged host information (no accidental "wallhack").

## 3. Bots: shooting (16b-2)

- Reuse the bullet raycast (8b-1) and damage (8b-2).
- Accuracy and fire rate per difficulty.
- Recoil/spread consistent with the weapon.
- Do not shoot without line of sight.
- The bot must not be perfect or omniscient.
- Bot randomness uses the project's deterministic PRNG, seeded per bot.

## 4. Bots: cover (16b-3)

- Choose a waypoint with no line of sight to the attacker.
- Do not stay glued to a wall.
- Reposition if it takes damage or loses the target.
- Cover the bomb site when appropriate.

## 5. Bots: round behaviour (16c)

- Buy according to economy and role.
- Attack/defend, plant/defuse.
- Four difficulties.
- Follow the round objective, not just chase players.
- In multiplayer, bots are part of the host; clients receive their state.

## 6. Spectator (15)

- Free camera.
- Follow a player in first/third person.
- Automatic director towards the action (close combat or bomb).
- On the network, the spectator receives snapshots; it does not simulate authority.
- When dead, the player may become a spectator if the round allows it.

## 7. Radio (17)

- Quick messages ("enemy spotted", "need help", "go A", etc.).
- Simple UI; keys or a light radial menu.
- In multiplayer, messages travel on the reliable channel.
- No spam: frequency limit.
- Text and/or pre-recorded voice; no microphone in v1.
- Incoming text is length-limited and validated as UTF-8 (it comes from the network).

## 8. Local statistics (18)

- Save to `config/stats.cfg` (the same own `key=value` parser as the settings, in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the earlier guide named `stats.json` here and `stats.dat` in task 18 — `stats.cfg` is the single decision).
- Kills, deaths, assists, rounds won, accuracy, play time.
- Local only; no telemetry or external sending.
- Do not block the game if the file is corrupt; use defaults.
- The format must be readable and versioned.
- Writes happen at round end, never inside the tick.

## 9. Tests

- Bots walk a map without getting stuck.
- They do not see through walls.
- They shoot and cause coherent damage.
- They take cover and re-plan.
- Round behaviour on the five maps.
- The spectator follows and does not break the render.
- Radio sends and shows messages.
- Stats persist after restart.
- All of the above except rendering run headless in CI.

## 10. Related documents

- `sistemas/03_MAPA_ZONAS_WAYPOINTS.md`
- `sistemas/05_ARMAS_GRANADAS.md`
- `multiplayer/03_INPUT_Y_EVENTOS.md`
- the `16*` task files of `tareas/fase4/`, `tareas/fase4/17_radio.md`, `tareas/fase4/18_stats.md` and `tareas/fase3/15_espectador.md`
