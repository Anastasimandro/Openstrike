# 03_INPUT_Y_EVENTOS — Continuous input, actions and validation

> `PKT_INPUT` carries continuous state and key presses; `PKT_EVENTO` carries
> discrete actions. Authority always belongs to the host. Format base:
> `06_REFERENCIA_GAME.md`. Decisions: D-05, D-17, D-24, D-25.
> The decoders live in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\` (safe code, fuzzed).

---

## 1. Principle

The client **does not send positions or results**. It sends intent:

- continuous state: movement, orientation and held buttons;
- discrete actions: fire, reload, weapon switch, grenade, plant, defuse, buy,
  radio.

The host applies the input at the corresponding tick, simulates and communicates
the result. The client predicts its movement, but does not decide damage, economy
or rounds.

## 2. `InputCmd` — 17 B at 30 Hz

| Field | Type | Bytes | Content |
|---|---|---|---|
| `tick` | `u32` | 4 | Client simulation tick |
| `wish_x` | `f32` | 4 | Movement direction on X (−1…1) |
| `wish_z` | `f32` | 4 | Movement direction on Z (−1…1) |
| `yaw` | `i16` | 2 | Angle ×100 |
| `pitch` | `i16` | 2 | Angle ×100 |
| `flags` | `u8` | 1 | Held buttons |
| **Total** | | **17** | |

`PKT_INPUT` packet = 1 B type + 17 B = **18 B**, channel 1, no flags.

### Bits of `flags`

| Bit | Name | Kind |
|---|---|---|
| 0 | `saltar_held` (jump) | held |
| 1 | `agachar_held` (crouch) | held |
| 2 | `caminar_held` (walk) | held |
| 3 | `disparar_held` (fire) | held |
| 4 | `recargar_pressed` (reload) | edge |
| 5 | `usar_pressed` (use) | edge |
| 6–7 | Reserved | must be 0 |

Edges (`pressed`) are consumed only once. If the packet is repeated because of
loss, the host does not execute the edge again. (The `06` summary lists
"jump, crouch, walk, shoot, reload" for the flags; this table is the detailed
layout and adds `use`.)

## 3. Frequency and application

- Client: captures every frame, sends at **30 Hz** (own accumulator).
- Host: applies input at **64 Hz**.
- Between two inputs there are ~2.13 ticks. The host keeps the last valid
  `InputCmd` and repeats it for at most **4 ticks** (~62 ms) to absorb jitter.
- After 4 ticks without a new input, movement is set to zero and
  `input_starvation` is counted. Held buttons are released; edges are not invented.
- The host **never waits** for an input to arrive in order to simulate.

Provisional values: 4 ticks and the 30 Hz threshold are adjusted only with
measurements from V-03/V-10.

## 4. Tick window and discarding

- The host stores `last_input_tick` per player.
- An `InputCmd` with an equal or earlier `tick` is discarded (duplicate or late).
- A `tick` more than **128 ticks** (~2 s) ahead of the host clock is discarded as
  invalid.
- The comparison uses a signed difference to handle the `u32` wrap.
- The simulation is not rewound to apply a late input.
- Discards are counted per player and reason.

## 5. Host validation

Before applying an `InputCmd`:

1. Exact length of 17 B (18 B packet) — enforced by `Reader`.
2. `wish_x`/`wish_z` finite (no NaN/Inf) and length ≤ 1.0; otherwise normalised
   or discarded.
3. Reserved bits of `flags` at 0.
4. `yaw`/`pitch` within the `i16` range (the type guarantees it).
5. Tick inside the window of section 4.
6. Rate limit: at most 60 commands/s per player (2× nominal).
7. The player exists, is alive and the phase allows movement.

An invalid input is discarded; it is not silently corrected or half-applied.

## 6. Discrete actions — `PKT_EVENTO` (0x07)

8 B header:

| Field | Type | Bytes |
|---|---|---|
| `tipo` | `u8` | 1 |
| `seq` | `u16` | 2 |
| `tick_cliente` | `u32` | 4 |
| `evento` | `u8` | 1 |

Payload per event:

| `evento` | Name | Payload | Bytes |
|---|---|---|---|
| 1 | `DISPARO` (fire) | `u8 weapon` + `u8 mode` | 2 |
| 2 | `RECARGA` (reload) | — | 0 |
| 3 | `CAMBIO_ARMA` (switch) | `u8 slot` | 1 |
| 4 | `GRANADA` (grenade) | `u8 type` + `i16 yaw` + `i16 pitch` | 5 |
| 5 | `PLANTA` (plant) | — | 0 |
| 6 | `DEFUSE` | `u8 start` | 1 |
| 7 | `COMPRA` (buy) | `u8 item` + `u8 quantity` | 2 |
| 8 | `RADIO` | `u8 message` | 1 |

- All travel on channel 0 with the reliable packet mode.
- `seq` is a per-player, per-session counter; it starts at 0 and rises by one.
- The payload never includes positions or client-computed damage.
- An unknown `evento` value is `Err(UnknownEvent)`, never a panic or a default.

## 7. Deduplication and late events

- ENet on channel 0 already delivers once and in order. Deduplication by `seq` is
  **defensive** (reconnection, application resend), not a second transport.
- Window of **64 events** per player with a 64-bit bitmap.
- `seq` inside the window and already seen → discard.
- `seq` outside the window because it is old → discard as late.
- New `seq` → shift the bitmap and process.
- An event whose `tick_cliente` is outside the 128-tick window is discarded: it is
  not replayed retroactively (D-24).
- `tick_cliente` is on the **sender's** clock (it starts when the client joins), so
  the host measures the window against that player's `last_input_tick`, never
  against its own tick.

## 8. Action validation

The host checks the real state before applying:

| Action | Checks |
|---|---|
| Fire | Active weapon, ammo, fire rate, alive state, phase |
| Reload | Weapon with magazine, reserve, not switching |
| Switch | Owned slot, no incompatible reload |
| Grenade | Owned type, per-round limit, not throwing another |
| Plant | T team, bomb in inventory, zone A/B, active phase |
| Defuse | CT team, near the bomb, kit for the short time |
| Buy | Buy phase, buy zone, money, free slot |
| Radio | Rate limit, valid message |

If an action is not valid:

- it is not applied;
- a reliable correction is sent to the client (a correction `PKT_EVENTO` or the
  authoritative state in the next snapshot);
- the reason is logged, with no automatic ban.

### 8.1 Host implementation (`13d-2`)

`C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\validate.rs` implements each row of the table as a pure check over `HostView` and `PlayerView` filled from the host state of the current 64 Hz tick. `Validator::validate_event` runs the per-player, per-event-type rate limit, the pure check and the bounded reason log. `event.client_tick` is never read for validation (`D-24`, `D-25`).

- **Rate limits** (TUNING; `06` fixes no table): fixed windows per player and event type. In event id order 1..8 (`Fire`..`Radio`), `EVENT_RATE_MAX = [32, 4, 8, 8, 4, 8, 16, 1]` and `EVENT_RATE_WINDOW = [64, 64, 64, 64, 64, 64, 64, 128]` ticks (`EVENT_RATE_WINDOW_TICKS` 64, `RADIO_RATE_WINDOW_TICKS` 128). Every event of a valid type is charged to its window before the payload checks; exceeding the window is `RateLimited`.
- **Fire**: `weapon` is the `WeaponId` index and must match the weapon in hand; `mode` is `0` or `1` (`FIRE_MODE_MAX` 1; the weapon table has no mode column); alive; phase `Buy` or `Active`; `Inventory::can_fire`; a non-knife weapon needs a non-empty magazine; the fire interval is `ceil(3840 / rpm)` ticks (`fire_interval_ticks`, 3840 = 64 × 60); a shot may arrive up to `FIRE_JITTER_TICKS` (4) early to absorb jitter, and `next_fire_credit` charges it to the tick it was due, so the long-run rate does not grow. The knife (zero magazine) can swing; the C4 is refused as `NoAmmo`.
- **Reload**: alive; active weapon with a magazine (knife and C4 are `NoMagazine`); not switching; ready; magazine below capacity; reserve above zero (`NoReserve`).
- **Switch**: alive; slot `0..5`; different from the active slot; owned; no switch already running. Switching while reloading is accepted because `8c`/`8d` cancel the reload on the switch and create no ammo.
- **Grenade**: alive; valid `GrenadeKind` index; `PlayerView.grenades[kind] > 0`; fewer than `GRENADE_PER_ROUND_LIMIT` (4, TUNING) thrown in the round; `GRENADE_THROW_TICKS` (26 ticks, TUNING, equal to `SWITCH_DRAW_TICKS`) since the last accepted throw. The per-round count resets when the host round number changes.
- **Plant**: phase `Active`; T; alive; `has_c4`; bomb in the `Carried` state; position in zone A or B (`validate_plant`).
- **Defuse**: `start` is `0` (release) or `1` (start), other bytes are `InvalidDefuseFlag`; CT; alive; bomb `Planted`; distance to the bomb ≤ `DEFUSE_RANGE` (80.0 map units, TUNING); the kit selects the expected time, 320 ticks with kit and 640 without.
- **Buy**: `item` `0..33` is the `WeaponId` index and `33..42` is `BUY_EQUIPMENT_ID_BASE` 33 plus the `Equipment::ALL` index (`BUY_ITEM_COUNT` 42); ids outside are `InvalidItem`, and knife and C4 are refused as `NoSlot`. `quantity` is 1 for weapons and `1..=4` (`BUY_MAX_QUANTITY` 4, TUNING) for equipment, and `price × quantity` must fit the balance. The remaining checks are phase `Buy` with `match_over` false, the team buy zone and a free weapon slot. Dead state is not checked, matching the table row.
- **Radio**: `message < RADIO_MESSAGE_COUNT` (8; ids `0..7`, the range task `17` reuses); at most one message per `RADIO_RATE_WINDOW_TICKS` (128 ticks).
- **Rejection**: `ValidationOutcome::Rejected { reason, correction: Correction::NextSnapshot { host_tick } }`. The action is not applied and no accepted-action timer moves; the reason is appended to a fixed 64-entry `ReasonLog` (newest kept, `dropped` counted) and per-slot counters (`accepted`, `rejected`, `rate_limited`) are updated; there is no automatic ban. The correction carries only the host tick because the next authoritative snapshot carries the state, so it reveals no hidden information.

## 9. Shots and latency

- The host validates the shot against the **current** state at the tick in which
  it processes it. The bullet trace of a remote shot rewinds the other players (D-25, lag compensation).
- The client may show muzzle flash and sound immediately; the impact and damage
  arrive confirmed.
- The difference between client and host is measured in V-09/V-10 and documented
  as a known limitation.

## 10. Security and authentication

- The 128-bit session token travels only in `PKT_CONEXION` (channel 0).
- It is **not** included in `PKT_INPUT`, `PKT_EVENTO` or broadcasts.
- No encryption in v1: the token and traffic can be observed on the local
  network. No protection against interception or impersonation is claimed.
- The host validates everything validatable; the client is never the authority.

## 11. Tests

- Headless test: serialize/deserialize `InputCmd` (17 B) and `PKT_EVENTO`
  (8 B + payload), with and without extra bytes (round trip + golden bytes).
- Duplicate, late, NaN and reserved-bit inputs → discarded.
- Repetition of the last 4 ticks and cut-off by starvation.
- Duplicate events inside and outside the 64 window.
- Invalid action (reload without reserve, buy without money) → correction.
- Fuzz targets `fuzz_decode_input` and `fuzz_decode_event` never panic.
- Manual 2-player test: movement, shot, reload and switch.

### 11.1 Match loop note (`13e-1`)

`openstrike-net::match_loop::HostMatch` receives channel-1 `PKT_INPUT` with `HostSession::poll_match`, feeds `InputQueues::receive_packet(slot, payload, host_tick)`, applies `InputQueues::apply_tick(slot, host_tick)` once per 64 Hz tick with `phys_input_from_cmd` and records snapshot history at each newly applied command tick (not on repeats/starvation). Channel-0 `PKT_EVENTO` is decoded/deduplicated by `EventWindows` and validated by `Validator` with the authoritative `HostView`/`PlayerView` of the host tick (`RoundPhase::Active`, round 1, fresh `Bomb` placeholder until `10a`/`10c`); accepted fire/reload/switch applies `Inventory::{consume_round,start_reload,request_switch}` and is broadcast reliably to all accepted peers; rejected events apply nothing, are logged in the bounded `ReasonLog` and request `Correction::NextSnapshot` (next snapshot forced). Host-local actions use the same validator/inventory path on slot 0.

`openstrike-net::match_loop::ClientMatch` sends `PKT_INPUT` from `ClientInput::poll` at 30 Hz on channel 1 and local fire/reload/switch actions as `PKT_EVENTO` on channel 0 with `EventSeq`/`EventWindows`. Because `PKT_EVENTO` carries no origin slot, the client matches an accepted own event by its fixed 64-entry sent-event echo ring (seq + client tick + payload); other broadcasts are counted as remote and have no V-01 HUD effect. The app maps left mouse to fire and R to reload for network matches only (offline `Play` is unchanged); slot keys/wheel select switches. No value of `06`, input/event wire format or rate changes.

## 12. Related documents

- `multiplayer/02_TRANSPORTE_ENET.md` — channels, sizes and sending.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md` — `lastInputTick` and reconciliation.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md` — token and handshake.
- `sistemas/05_ARMAS_GRANADAS.md` — weapon rules.
- `sistemas/06_RONDAS_ECONOMIA_C4.md` — phases and buying.
