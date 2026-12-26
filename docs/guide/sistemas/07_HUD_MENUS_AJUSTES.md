# 07_HUD_MENUS_AJUSTES — Interface, menus and settings

> Systems 7, 11 and 12. Tasks: `7a-1`, `7a-2`, `7b`, `7c-1`, `7c-2`, `11`,
> `12a`, `12b`, `12c`. Everything here is in `C:\Users\A\Proyectos\Openstrike\crates\openstrike` except the settings parser
> and the HUD data model (`C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`).

---

## 1. Principles

- Interface readable at 1280×720 and lower resolutions.
- Warm game palette; black/grey/orange; Rajdhani font or similar (licence
  compatible with GPLv3).
- No heavy dependencies; SDL2_ttf + GL textures.
- No per-frame heap allocation; fixed buffers and lists.
- All UI must be cheap for the 310M.

## 2. Text and shapes (7a-1, 7a-2)

- `7a-1`: load TTF, render text to a GL texture, draw a 2D quad with an
  orthographic projection; disable depth test and restore state.
- `7a-2`: solid and bordered rectangles; bars, panels, backgrounds
  (`renderer/draw2d.rs`: `rect`, `border`, `line`, `bar` on one fixed vertex
  batch, so a whole panel layer is one draw call; one unit is one pixel at any
  drawable size, and the 3D state is restored after the batch).
- Cache text textures that do not change; do not regenerate every frame.
- Limit the number of glyphs/textures to avoid saturating VRAM.
- Number formatting uses a stack buffer (`write!` into a fixed `FixedStr`), not
  `format!`.

## 3. Basic HUD (7b)

Elements:

- HP and armor.
- Money.
- Current ammo/reserve.
- Active weapon.
- Dynamic crosshair (opens when moving/shooting).
- Damage flash.
- Bomb indicator when applicable.

Design:

- Bottom bar in CS:GO style.
- `HudState` decoupled from `PhysPlayer` so systems are not coupled.
- The HUD reads confirmed state; on the network, it does not invent values.

**Implemented in `7b` (repo `0.0.20`).** `HudState` is
`crates/openstrike-core/src/hud_state.rs`: the read-only view of one frame, with the
field types `06` already fixes (`u8` health/ammo, `u16` money, the weapon name in a
`FixedStr<24>`), the `HudPhase` of `10a` (`None` until that task exists) and the two
pure timers — the dynamic `Crosshair` (opens with speed and shots, closes when still)
and the `DamageFlash` (16 ticks, linear fade). The drawing is
`crates/openstrike/src/renderer/hud.rs`: one shape batch of `7a-2` for the bottom bar,
both bar tracks and fills, the crosshair, the C4 panel and the full-screen flash, plus
one cached line of `7a-1` per label and number — eight draw calls for a full frame.
`HudLayout` anchors the bar to the bottom edge and works in whole pixels, so the layout
is identical at 1280×720 and 1024×768. `main.rs` feeds the crouch flag and the
horizontal speed of the tick; until `8e`, `8a`, `10b`, `10a` and `10c` exist, everything
else comes from the documented `HudState::stub()` (800 money and the AK-47 30/90 of
`06`; the two 100-point full-bar scales are presentation and belong to `8e`).
The radar, the kill feed, the timer and the scoreboard stay with `7c-1`/`7c-2`.

## 4. Radar and kill feed (7c-1)

- Radar: team positions on a mini-map; uses map bounds and zones.
- Kill feed: fixed circular array (max. 5 entries), 5 s fade.
- Do not show enemies that should not be visible.
- On the network, the host decides what information is shared.

**Implemented in `7c-1` (repo `0.0.31`).** The data is in
`crates/openstrike-core/src/hud_state.rs`: `Radar` holds the `bounds_min`/`bounds_max`
of `M-4` on the XZ plane and a fixed table of 10 blips, and its
`push_enemy(x, z, visible)` refuses an enemy the host has not confirmed, so a client
cannot build a wallhack; `KillFeed` is a ring of 5 `KillEntry` (320 ticks = 5 s, a
64-tick linear fade, `add(killer, victim, weapon)`, names in `FixedStr<24>`, the line
`killer  >  victim (weapon)` built on the stack), advanced by `HudState::tick`.
`crates/openstrike/src/renderer/radar.rs` holds the drawing: `RadarLayout` (a 150 px
square panel at the top-left margin), `KillFeedLayout` (right-aligned rows from the
top-right margin), the pure `project` transform (one scale for both axes, so a wide
map keeps its shape, clamped inside the panel), `fade` and `draw_radar`. The radar
joins the one shape batch of `Hud::draw` and the feed adds at most five faded text
lines. Nothing here fills the state yet: `main.rs` is outside that card's §7, so the
bounds, the blips and the kills arrive with `13b-1`, `8e`, `9b` and `13d`.

## 5. Timer and scoreboard (7c-2)

- Round and bomb timer.
- CT/T score.
- Current phase.
- It may use stubs of the rounds module before `10a` exists; do not duplicate
  state.

**Implemented in `7c-2` (repo `0.0.43`).** `HudState` carries `round_ticks_left`, `ct_score`,
`t_score` and `bomb_ticks_left`; `read_rounds(&Rounds)` copies the phase, the phase timer and
both scores from `10a` and never ticks or edits the machine. `format_timer` writes `M:SS` into a
`FixedStr<12>` on the stack (seconds rounded up, so one tick left reads `0:01`) and
`score_line` writes `CT n — n T` into a `FixedStr<24>`. `renderer/hud.rs` draws the timer and
the score under the phase pill only while the phase is not `HudPhase::None`, and the bomb
timer inside the C4 panel (66×56) while `bomb_active`; `main.rs` is outside §7 of the card, so
wiring the state in the game loop stays pending.

## 6. Main menu (12a, 12b)

- `12a`: 3D background scene with an orbital camera; same renderer, another camera.
- `12b`: side panel, buttons Play/Settings/Credits/Quit.
- Global state machine MENU ↔ GAME.
- Do not load the full game map if unnecessary; use a light scene.

**Implemented in `12a` (repo `0.0.48`).** `app/src/ui/state.rs` holds `AppState`
(`Menu` default, `Game`) and `StateEvent` (`StartGame`, `ReturnToMenu`) with an `apply`
that ignores unrelated or repeated events. `app/src/ui/menu_scene.rs` holds `MenuScene`:
an allocation-free orbit (radius 100, height 96 around `(0, 40, 0)`, 6°/s through
`openstrike_core::math`) whose `camera()` always looks at the centre and whose `update`
clamps bad steps to `MENU_MAX_STEP_S` (0.25 s) and wraps at 360°. The scene is the light
map `assets/maps/menu_scene.json` (8 faces, 66 vertices, 8 materials), loaded through the
existing loader and renderer under `MENU_SCENE_DRAW_CALL_BUDGET` (10). `main.rs` starts in
`Menu` with only that map loaded and no simulation; `Enter`/`Space` loads the complete game
map and `Simulation` on the first `Menu -> Game`, `Backspace` drops it and reloads the menu
map, and `Menu` ticks no physics or network and draws no HUD. The 64 Hz loop, settings
screen, HUD and F3 panel stay in `Game`. Buttons and the Play/Settings/Credits/Quit panel
arrive with `12b`.

**Implemented in `12b` (repo `0.0.49`).** `app/src/ui/menu.rs` holds the `MainMenu` side
panel: `MenuAction` (`Play`, `Settings`, `Credits`, `Quit`, with `ALL` in draw order and
`label`), the pure `MenuLayout` (rebuilt from the drawable size on every draw, so the panel
sits on the right margin at 1280×720 and 1024×768 and the focus survives a resolution
change), `MainMenu` (`new`, `reset`, `move_focus`, `hover`, `click`, `activate`,
`close_credits`, `credits_open`, `draw(&mut Renderer) -> u32`) and the fixed
`CREDITS_LINES` (GPLv3, SDL2, OpenGL, Rajdhani font, authors). The panel and its four
buttons are one shape batch; each label is one cached text line, and hover and keyboard
focus share the same highlighted button. `main.rs` maps arrows/WASD to the focus and
Enter/Space to the focused button (auto-repeat ignored), mouse motion to `hover` and the
left button to `click`; `Play` starts the offline match, `Settings` opens the screen of
`11` over the menu scene and returns on Escape, `Credits` toggles its overlay (Escape or
a click closes it), `Quit` ends the loop cleanly, and `Game -> Menu` resets the focus to
Play. One shape batch plus cached text lines, zero allocations in steady frames.

## 7. Multiplayer menu (12c)

- Create match (host) and join by IP/port.
- Player name.
- Number of players and connection state.
- Invite code if it exists; remember that it identifies, it does not authenticate.
- Show clear errors: port in use, incompatible version, timeout, host full.
- Do not implement a server browser or NAT punch in v1.

**Implemented in `12c` (repo `0.0.53`).** `app/src/ui/multiplayer_screen.rs` holds
`MultiplayerScreen` with the Choose (Create match / Join match), Create (name, port, map)
and Join (address/hostname, port, token, name) pages, keyboard editing and
`ConnectionState` (`Idle`, `Hosting`, `Connecting`, `Connected { slot }`, `Error`).
Create binds `HostSession` on the chosen UDP port, generates the 128-bit token with
`getrandom` (shown as 32 hex characters to share) plus an independent invite code that
identifies the session and does not authenticate, and shows the LAN IP, port and token.
Join drives `ClientSession`; rejections map to the messages of `multiplayer/05` §5
(different version, wrong token, host full, timeout, host closed, busy port). The token is
never logged or broadcast. `service()` is polled once per frame without blocking the
render, and Enter retries after an error. `menu.rs` adds the `MULTIPLAYER` button; there is
no server list and no NAT punch (v1). No encryption: the panel states that traffic is in
the clear.

## 8. Settings (11)

- Video: resolution, fullscreen, vsync, field of view, weapon field of view.
- Audio: master/effects volume.
- Mouse: sensitivity, inversion, raw input if feasible.
- Keyboard: rebinding.
- Crosshair: size, color, style.
- Network: name, port, last IP.
- Save/load `config/settings.cfg` with an own `key=value` parser (in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`,
  fuzzed, returns defaults on any error).
- Accessible from the menu and with ESC in game.
- Validate values on load; if the file is missing, use defaults.
- The fixed 1280×720 projection must become a function of the chosen
  resolution (see `03_CODIGO_MAP.md` A.3).

**Implemented in `11` (repo `0.0.47`).** `core/src/settings.rs` holds `Settings` and the
`config/settings.cfg` format (`version=1`, `key=value`, own parser, no extra crate): video
(`video_width`/`video_height` 640..=3840 × 480..=2160, `fullscreen`, `vsync`, and since repo `0.0.75` `fov` 70..=110 and `weapon_fov` 54..=68), audio
(`master_volume`/`effects_volume` 0..=100), mouse (`mouse_sensitivity` 0.01..=1.0,
`mouse_invert`, `mouse_raw`), the 12 `Action` bindings (`key_*`, canonical names of the
`KEY_NAMES` table shared by Windows and Linux), crosshair (`crosshair_size` 1..=24,
`crosshair_color`, `crosshair_style` cross/dot/circle) and network (`player_name`,
`network_port` 1024..=65535, `last_ip`). `normalize` resets every out-of-range value to its
default; an unknown version or non-UTF-8 file returns the defaults; `rebind` exchanges two
actions that share a key; `save` writes a temporary file and renames it over the target.
`app/src/ui/settings_screen.rs` draws the panel over the game (six tabs, one shape batch,
stack-formatted lines, no allocation per frame) and edits the `Settings` value. `main.rs`
loads the file at start-up, creates the window at the chosen resolution, applies the
sensitivity, the Y inversion and the combined master × effects gain to the mixer channels,
opens the screen with ESC (Tab/Q/E tabs, arrows adjust, Enter rebinds on the Keys tab) and
saves on close and at exit. `Renderer::resize` rebuilds the perspective from the drawable
size on a window resize. Findings: fullscreen, vsync, raw input and the crosshair drawing
need `platform/window.rs` / `renderer/hud.rs`, which are outside §7 of the card, so those
values are stored and shown but only the startup resolution, the volumes, the sensitivity
and the bindings take effect in the game loop; the player name and last IP are shown and
persisted but have no text-entry widget yet.

## 9. Tests

- Text readable and without flicker.
- HUD updated with HP, money, ammo and weapon.
- Radar/kill feed/timer with real data or stubs.
- Menu navigable with keyboard and mouse.
- Settings persist after restart.
- Multiplayer menu connects to a test host and shows errors.
- No leaks of GL or TTF textures.
- The settings parser and `HudState` logic are unit-tested in CI.

## 10. Related documents

- `05_REFERENCIA_LIBS.md` — SDL2_ttf, GL 2.1.
- the task files `tareas/fase2/7a-1_texto_ttf.md`, `tareas/fase2/7a-2_formas_2d.md`, `tareas/fase2/7b_hud_basico.md`, `tareas/fase2/7c-1_radar_killfeed.md`, `tareas/fase2/7c-2_timer_marcador.md`, `tareas/fase2/11_ajustes.md`, `tareas/fase2/12a_menu_escena.md`, `tareas/fase2/12b_menu_ui.md`, `tareas/fase2/12c_menu_multiplayer.md`.
