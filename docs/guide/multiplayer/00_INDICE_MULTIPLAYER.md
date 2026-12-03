# 00_INDICE_MULTIPLAYER — Single network specification

> One architecture, based on ENet 1.3.18 (through the `rusty_enet` crate). There
> is no second network design in parallel. The v5–v6.5 audits remain as
> historical reference (`07_DECISIONES.md`, R-xx), not as normative text.

---

## 1. Documents

| File | Content |
|---|---|
| `multiplayer/01_ARQUITECTURA.md` | Roles, authoritative host, loop, states, limits |
| `multiplayer/02_TRANSPORTE_ENET.md` | ENet, peers, channels, packets, limits, memory |
| `multiplayer/03_INPUT_Y_EVENTOS.md` | Continuous input, actions, dedup, late events, validation |
| `multiplayer/04_SNAPSHOTS_PREDICCION.md` | Snapshots, header, prediction, reconciliation, interpolation |
| `multiplayer/05_CONEXION_NAT_RECONEXION.md` | LAN, Radmin, Internet, authentication, reconnection |
| `multiplayer/06_PRUEBAS_Y_RENDIMIENTO.md` | V-01…V-13, metrics and criteria |

## 2. Reading order

1. `multiplayer/01_ARQUITECTURA.md`
2. `multiplayer/02_TRANSPORTE_ENET.md`
3. `multiplayer/03_INPUT_Y_EVENTOS.md`
4. `multiplayer/04_SNAPSHOTS_PREDICCION.md`
5. `multiplayer/05_CONEXION_NAT_RECONEXION.md`
6. `multiplayer/06_PRUEBAS_Y_RENDIMIENTO.md`

## 3. Rules that are not negotiable

- Authoritative player-host; 10 real players including the host.
- Simulation 64 Hz, input 30 Hz, snapshots 20 Hz (base in `06`).
- ENet 1.3.18; no own ACK/windows/pool.
- Channel 0 reliable; channel 1 unreliable sequenced.
- `InputCmd` 17 B; player state 31 B in `06` (layout and offsets in
  `multiplayer/04_SNAPSHOTS_PREDICCION.md`).
- `lastInputTick` in the feedback header of the snapshot.
- No mandatory dedicated server, no host migration in v1.
- No encryption in v1; no protection that does not exist is claimed.
- 2 Mbit/s is a reference, not an admission rule.
- **Rust rules for the wire** (`04_REFERENCIA_C99.md` §10): explicit
  little-endian `Writer`/`Reader`, no `transmute`/packed casts, validate before
  use, every decoder fuzzed, the simulation bit-identical on all platforms.

## 4. Sources

- Base values: `06_REFERENCIA_GAME.md`
- Decisions: `07_DECISIONES.md`
- Hypotheses: `08_HIPOTESIS_PRUEBAS.md`
- Tasks: `../tareas/fase3/`
- Real code: `03_CODIGO_MAP.md`

## 5. State

The network is not implemented (not even in C). `13a-1` is the first network
task and can only start after the Rust migration gate `M-9`. Until code exists,
everything in this folder is specification, not measurement.
