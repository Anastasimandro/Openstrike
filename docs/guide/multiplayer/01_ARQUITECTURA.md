# 01_ARQUITECTURA — Authoritative host and network cycle

> Main architecture document. It does not define packet sizes; those live in
> `multiplayer/02_TRANSPORTE_ENET.md` and `multiplayer/04_SNAPSHOTS_PREDICCION.md`.
> Game logic of the network lives in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\` (safe, deterministic,
> headless-testable); the transport lives in the `openstrike-net` crate (`C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`, no SDL dependency).

---

## 1. Roles

| Role | Responsibility |
|---|---|
| **Host** | Simulates the world at 64 Hz, validates input/events, emits snapshots, decides rounds |
| **Client** | Captures input, predicts its player, receives snapshots, interpolates remotes |
| **Spectator** | Receives snapshots; does not send game input |
| **ENet peer** | Transport connection; it is not a player |
| **Player slot** | 0–9; identifies the player in the world |

The host is also a player (slot 0). Clients take slots 1–9. A transient
reconnection peer does not occupy a player slot until the handshake completes.

## 2. Limits

- At most 10 real players, host included.
- `peerCount = 10`: 9 remote + 1 transient reconnection slot.
- If there is no slot, the attempt is rejected temporarily; the client may retry.
- No mandatory dedicated server in v1.
- No host migration: if the host leaves, the session ends.

## 3. Host cycle

```text
every frame:
  service ENet (timeout 0, do not block)
  process connect/disconnect/receive
  tick accumulator:
    for every 64 Hz tick:
      apply the tick's pending inputs
      apply valid events
      simulate the world (physics, weapons, grenades, rounds)
      collect outgoing events
  snapshot accumulator (20 Hz):
    build snapshot
    send to each client (unicast, with lastInputTick)
  flush ENet
```

Rules:

- The ENet service call never blocks the frame (timeout 0).
- The host does not wait for a client to simulate.
- Missing inputs are covered by the policy of `multiplayer/03_INPUT_Y_EVENTOS.md`.
- Invalid events are discarded and, if appropriate, the client is corrected.
- The host does not trust client positions; only its validated input.
- **The tick itself allocates nothing** (`D-38`): the network layer uses fixed
  ring buffers for queues, snapshot buffers and event lists.

## 4. Client cycle

```text
every frame:
  service ENet (timeout 0)
  process snapshots/events
  capture local input
  input accumulator (30 Hz):
    send InputCmd
  tick accumulator (64 Hz):
    predict the local player with physics::pmove::tick
  reconcile if a snapshot arrived
  interpolate remotes for render
```

- Prediction uses the same `tick` and the same map as the host (bit-identical on
  Windows and Linux: `04_REFERENCIA_C99.md` §6).
- Reconciliation happens when a snapshot is received, not every frame.
- Remote interpolation uses its own render time, not the local alpha.
- The client does not modify the authoritative world.

## 5. Clock and ticks

- Simulation tick: `u32`, 64 Hz.
- `tick_servidor` in the snapshot header.
- `InputCmd.tick` identifies the client tick.
- `lastInputTick` in the feedback header says up to which input the host
  processed for that client.
- Tick differences use signed integer arithmetic (`wrapping_sub` as `i32`) to
  handle the wrap.
- No global wall clock is synchronised; ticks and snapshot timestamps are
  enough.

## 6. Authority

| Action | Authority |
|---|---|
| Movement | Host; client predicts |
| Shooting | Host validates and applies damage |
| Reload/switch/use | Host validates the state machine |
| Grenade | Host simulates; client predicts effects |
| Economy/buying | Host |
| Round/C4 | Host |
| Death/respawn | Host |
| Bots | Host |
| HUD | Client shows confirmed/predicted state |

The client may show immediate effects (muzzle flash, sound), but not decide
damage, economy or rounds.

## 7. Session states

```text
LOBBY → CONNECTING → PLAYING → ROUND_END → PLAYING
                         ↓
                    DISCONNECTED
```

- **LOBBY:** host waiting for players; map and rules visible.
- **CONNECTING:** version/token handshake; provisional slot.
- **PLAYING:** active simulation.
- **ROUND_END:** transition, reset.
- **DISCONNECTED:** lost peer; slot released; clear message.

## 8. Failures and recovery

- **Peer timeout:** ENet detects it; release the slot and notify.
- **Host leaves:** session ends; no migration in v1.
- **Client leaves:** release the slot; the rest continue.
- **Reconnection:** new handshake, free slot, respawn at the start of the next
  round or spectator.
- **Invalid packet:** discard; never crash (**a decoder never panics: it
  returns `Err`**, enforced by fuzzing); count it for diagnostics.
- **Incompatible version:** reject with a reason.
- **Host full:** reject temporarily; allow retry.

## 9. What is not done in v1

- The whole world is not replicated with delta compression.
- Shot latency is not compensated.
- Remote movement is not extrapolated.
- The host is not migrated.
- Traffic is not encrypted.
- No mandatory discovery server is added.

## 10. Related documents

- `multiplayer/02_TRANSPORTE_ENET.md` — peers, channels, packets.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — what travels and how it is validated.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md` — snapshots and reconciliation.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md` — connection and reconnection.
- the `13*` task files of `tareas/fase3/` — implementation.
