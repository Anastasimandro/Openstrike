# 02_TRANSPORTE_ENET — ENet 1.3.18, peers, channels and packets

> Source of the base types: `06_REFERENCIA_GAME.md` (0x01–0x06).
> This document fixes the transport and the extensions; it does not redefine
> gameplay values. Decisions: D-10…D-14, D-18, D-22, D-35, D-43.
> Wire encoding rules (explicit little-endian, no `transmute`, fuzzed decoders):
> `04_REFERENCIA_C99.md` §10.

---

## 1. Version and integration

- **ENet 1.3.18 protocol**, through the **`rusty_enet`** crate (a port of ENet
  1.3.18 with a safe Rust API), pinned with an exact version (`=0.4.x`) in
  `Cargo.toml`; `Cargo.lock` is committed.
- It is added in task `13a-1` as a normal dependency: there is no vendoring and
  no download in CI. `cargo deny` checks licence and advisories.
- The crate is wrapped by `openstrike-net` (`C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`); no other module imports it.
- It uses `std::net::UdpSocket`; on Windows this means `ws2_32` only (the
  Windows 7 import gate of `M-2` covers it).
- The version is not upgraded without a recorded decision and a measurement.
- **Because the crate is a transpilation of the C library**, the task `13a-4`
  adds an interoperability test against a C ENet 1.3.18 build, and every packet
  decoder is fuzzed (`H-16`).

## 2. Creating the host

Conceptual (check the crate documentation for the exact signatures of the
pinned version):

```rust
let socket = UdpSocket::bind(("0.0.0.0", 27015))?;      // 27015 is the default port
let host = Host::new(socket, HostSettings { peer_limit: 10, channel_limit: 2, .. })?;
```

| Parameter | Value | Meaning |
|---|---|---|
| `peer_limit` | 10 | 9 remote peers + 1 transient reconnection slot |
| `channel_limit` | 2 | channel 0 reliable, channel 1 unreliable sequenced |
| incoming bandwidth | 0 | no limit imposed by ENet; measured before limiting |
| outgoing bandwidth | 0 | same |

- **Real players:** 10 at most, host included.
- **ENet peers:** they are not equivalent to players. The transient slot does not
  occupy a player slot until the handshake completes.
- **Host full:** if the 9 remote slots and the transient one are taken, the attempt
  is rejected temporarily and the client may retry.
- **Host as client:** the host also creates a client `Host` for its own local
  player; it does not connect to itself over loopback.

### `duplicate peers`

The limit on connections from the same address is an independent field of the
ENet host. It keeps its default; **the project does not change it in v1**. If a
task proposes changing it, it must justify the reason and prove that it does not
block a legitimate reconnection from the same IP.

## 3. Channels

| Channel | Mode | Use |
|---|---|---|
| 0 | Reliable, ordered | Handshake, events, rounds, chat, corrections |
| 1 | Unreliable **sequenced** | `PKT_INPUT` and `PKT_SNAPSHOT` |

- Real-time packets use the normal unreliable send (no flags).
- **Forbidden:** the unsequenced flavour for input and snapshots.
- ENet discards old or out-of-order packets on channel 1; that logic is not
  rebuilt by hand.
- No channels are added without a measured need.

## 4. Packet types

| Value | Name | Channel | Origin |
|---|---|---|---|
| `0x01` | `PKT_SNAPSHOT` | 1 | `06` |
| `0x02` | `PKT_INPUT` | 1 | `06` |
| `0x03` | `PKT_EVENTO_RONDA` | 0 | `06` |
| `0x04` | `PKT_CHAT` | 0 | `06` (reserved; unused in v1, F-17) |
| `0x05` | `PKT_CONEXION` | 0 | `06` |
| `0x06` | `PKT_DESCONEXION` | 0 | `06` |
| `0x07` | `PKT_EVENTO` | 0 | Extension of this guide (D-17) |

`06` keeps 0x01–0x06. `PKT_EVENTO` is an additive extension: it does not
renumber or reinterpret existing values. In Rust the type is a `#[repr(u8)]`
enum with `TryFrom<u8>`; an unknown value is `Err`, never a panic.

## 5. Sizes with exact composition

### 5.1 `PKT_INPUT`

`06` defines `InputCmd` with **17 B**:

| Field | Type | Bytes |
|---|---|---|
| `tick` | `u32` | 4 |
| `wish_x` | `f32` | 4 |
| `wish_z` | `f32` | 4 |
| `yaw` | `i16` | 2 |
| `pitch` | `i16` | 2 |
| `flags` | `u8` | 1 |
| **Total** | | **17** |

Wire packet = `u8 type` (1) + `InputCmd` (17) = **18 B**.

### 5.2 `PKT_SNAPSHOT`

Feedback header of **15 B**:

| Field | Type | Bytes |
|---|---|---|
| `tipo` | `u8` | 1 |
| `num_jugadores` | `u8` | 1 |
| `ronda` | `u16` | 2 |
| `tick_servidor` | `u32` | 4 |
| `fase` | `u8` | 1 |
| `score_ct` | `u8` | 1 |
| `score_t` | `u8` | 1 |
| `lastInputTick` | `u32` | 4 |
| **Total** | | **15** |

Player state: **31 B** serialized (D-15), with the offsets of
`multiplayer/04_SNAPSHOTS_PREDICCION.md`.

Payload = `15 + N * 31` bytes, with `N` players included:

- `N = 1`: `15 + 31 = 46 B`.
- `N = 5`: `15 + 155 = 170 B`.
- `N = 10`: `15 + 310 = 325 B`.

These are **application payload** bytes; the transmitted datagram adds UDP/IP and
the ENet header (see the MTU and payload limits).

### 5.3 `PKT_EVENTO`

**8 B** header + variable payload:

| Field | Type | Bytes |
|---|---|---|
| `tipo` | `u8` | 1 |
| `seq` | `u16` | 2 |
| `tick_cliente` | `u32` | 4 |
| `evento` | `u8` | 1 |
| **Header total** | | **8** |

The payload is defined per event in `multiplayer/03_INPUT_Y_EVENTOS.md`. No
structs with padding are sent: everything is packed and little-endian
(encoded field by field).

### 5.4 `PKT_CONEXION` (proposal for `13a-2`)

| Field | Type | Bytes |
|---|---|---|
| `tipo` | `u8` | 1 |
| `version_protocolo` | `u16` | 2 |
| `token` | `[u8; 16]` | 16 |
| `slot_solicitado` | `u8` | 1 |
| `nombre` | `[u8; 32]` | 32 |
| **Total** | | **52** |

The session token is 128 bits (16 B). The name is truncated to 31 bytes + a zero
terminator and must be valid UTF-8 (invalid → rejected). The exact format is
fixed in `13a-2`; this block is the reference.

## 6. Three different limits

They are not mixed. The 1200 B value is **not** the limit of a reliable message.

| Limit | Value | Applies to |
|---|---|---|
| MTU / datagram | 1400 B (ENet default) | A whole UDP datagram, headers included |
| Real-time payload | **≤ 1200 B** | Application payload of a `PKT_INPUT` or `PKT_SNAPSHOT` |
| Reassembled reliable message | **64 KiB (65 536 B) application limit** | Application payload of a channel-0 message after ENet reassembly |

- 1200 B leaves margin for UDP/IP and ENet headers; it is a safety budget, not a
  measured MTU.
- An 8,000 B reliable message is fragmented by ENet and reassembled; it is not
  rejected for exceeding 1200 B.
- **Fixed in `13a-3`:** 64 KiB stays the application limit (`RELIABLE_MESSAGE_MAX`
  65 536). The `13a-3` test sends 8,000 B on channel 0 and receives it reassembled
  byte for byte; ENet fragments it transparently (about 6 fragments at the 1400 B
  MTU). A reliable message of 65 537 B is rejected at the source. No larger message
  is needed by any packet of this guide (the largest, a 10-player snapshot, is
  325 B).

## 7. Sending and receiving

```rust
// Real time: channel 1, unreliable sequenced
peer.send(1, &Packet::unreliable(&buf[..len]))?;
// Reliable: channel 0
peer.send(0, &Packet::reliable(&buf[..len]))?;
// flush once per frame
host.flush();
```

The Rust API (`13a-3`, `openstrike-net`):

```rust
// Real time: channel 1, Packet::unreliable (sequenced), <= 1200 B
Transport::send_realtime(&mut self, peer, kind: PacketType, data: &[u8])?;
// Reliable: channel 0, Packet::reliable, <= 65 536 B
Transport::send_reliable(&mut self, peer, kind: PacketType, data: &[u8])?;
// Receive: validated kind, channel and payload borrowed from a fixed 64 KiB buffer
Transport::poll(&mut self) -> Result<Option<NetEvent<'_>>, TransportError>;
```

Rules:

- A failed send returns `Err`; it is counted and logged, never ignored.
- Ownership of packet buffers is handled by the crate (no manual destroy).
- The host is serviced every frame with a non-blocking call (timeout 0); it never
  blocks the frame.
- Every received packet is parsed with `Reader` before use (`04` §10).
- Nothing is sent from inside the tick-by-tick simulation loop: data is
  accumulated and flushed once per frame.
- Send buffers are fixed and reusable; no memory is reserved per packet in the
  game loop. Where the crate itself allocates per packet, the allocation is
  confined to `transport.rs`, measured (`H-08`, `H-18`) and listed as an
  accepted exception in `D-38` only if the measurement shows it is unavoidable.

## 8. Connection and disconnection

- `host.connect(addr, 2 channels, 0)` starts the handshake with 2 channels.
- The client waits for the connect event; if it does not arrive within 5 s, it
  aborts with a peer reset and shows an error.
- Orderly disconnection: request the disconnect and wait for the event; if it
  does not arrive within 3 s, reset the peer.
- Peer timeout: configured explicitly (proposal: 5,000 ms) and documented in
  `13a-2`.
- A disconnected peer releases its player slot; the transient slot stays
  available.

## 9. Memory and allocator

- The crate uses the standard Rust allocator at connection-management time.
- **No** own packet or peer pool in v1 (D-22).
- Provisional budget: **< 10 MB** for the network layer with 10 peers (H-08).
  Measured in V-12; it is not a closed figure.
- No memory is reserved per tick or per snapshot. Serialization buffers are
  fixed-size arrays at the maximum size.

## 10. Errors and diagnostics

- Counters: bytes/s per peer, packets sent/received, discards by size, active
  peers, transient slot occupied. `13a-3` adds the fixed `NetStats` counters in
  `openstrike-net/src/stats.rs` (feature `net-stats`, on by default; switchable
  off): packets sent/received, bytes sent/received, discards by size and by
  type, and a one-second window bytes/s rate for both directions.
- A packet whose `len` is shorter than its header is discarded and counted.
- A real-time packet larger than 1200 B is rejected at the source (serialization
  bug); it is not sent.
- A reliable message larger than 64 KiB is rejected at the source.
- Transport errors are logged with their error value; they are not ignored.

## 11. Verification

- `13a-4`: headless loopback test (connect, send, receive, disconnect, timeout)
  without window or SDL, **plus** the interoperability test against C ENet 1.3.18.
- `13e`: real 2-player test on LAN.
- V-07: 10 players; peers, transient slot and traffic are checked.
- No figure in this document is a measurement; measurements go to
  `08_HIPOTESIS_PRUEBAS.md`.

## 11.1 Match poll and send surface (`13e-1`)

`HostSession`/`ClientSession` keep `service`/`TransportEvent` unchanged for the handshake tests and add the match path used by `openstrike-net::match_loop`:

- `HostSession::poll_match(now_ms)` / `ClientSession::poll_match(now_ms) -> Result<Option<MatchPacket>, TransportError>`: process handshakes on the non-blocking path and return validated `PKT_INPUT`/`PKT_EVENTO` (host, from accepted peers) or `PKT_SNAPSHOT`/`PKT_EVENTO` (accepted client) copied into a fixed `MatchPacket` (`MATCH_PACKET_MAX` 512 B; payload includes the leading type byte). Unlike the legacy `service` path (64 B `EVENT_PAYLOAD_MAX`), `poll_match` uses `Transport::poll` full validated payloads. Unexpected types/channels are discarded and counted (`HandshakeCounters::discarded` or `ClientSession::discarded`).
- `HostSession::send_reliable(peer, kind, data)` / `send_realtime(peer, kind, data)` / `flush()` and the same send/flush methods on `ClientSession` (to the connected host after acceptance). `stats()`/`sample_stats(now_ms)` forward `NetStats` under `net-stats`.
- No wire format, channel, rate or token rule changes; the session token is still never logged.
- Transient peer-reset socket errors from `Host::service` (`ConnectionReset`, `ConnectionRefused`, `ConnectionAborted`, `TimedOut`, `Interrupted`, `WouldBlock`; on Windows `WSAECONNRESET` 10054 after a peer closes its UDP socket without waiting for the ENet disconnect) are treated as an empty poll in `Transport::poll` and `Transport::service`. The host keeps serving the remaining peers and ENet releases the gone peer by its 5 s timeout; a real socket failure still returns `TransportError::Service`.

## 12. Related documents

- `multiplayer/01_ARQUITECTURA.md` — roles and cycles.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — input and event content.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md` — header and player state.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md` — handshake, token and reconnection.
- `05_REFERENCIA_LIBS.md` — crate and ENet usage.
