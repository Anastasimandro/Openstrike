# 05_CONEXION_NAT_RECONEXION — LAN, Radmin, Internet, token and reconnection

> Connectivity order: **LAN → Radmin → direct Internet with port forwarding**.
> NAT punch, UPnP, NAT-PMP, PCP, STUN, external signalling, a discovery server
> and host migration remain future work (D-20, F-06…F-09). Decisions: D-19, D-21.

---

## 1. v1 topology

| Mode | How it connects | Priority |
|---|---|---|
| LAN | Host local IP + UDP port 27015 | 1 |
| Radmin VPN | Radmin virtual IP + port | 2 |
| Direct Internet | Public IP + port forwarded on the router | 3 |

- IPv4 only in v1.
- The host listens on `0.0.0.0:27015` (configurable port).
- The client enters IP/hostname and port; there is no server list.
- No mandatory dedicated server or external service.
- The host is just another player (slot 0).

## 2. Handshake

```text
Client                           Host
  host.connect(2 channels)
        ────────────────────────►  Connect event
  PKT_CONEXION (channel 0)
   version_protocolo, token,
   slot_solicitado, nombre
        ────────────────────────►  validates version, token, slot
                                    and name
  PKT_CONEXION response
   accepted / rejection reason
        ◄────────────────────────
  PKT_SNAPSHOT / events         ← initial session state
```

- `PKT_CONEXION` request is the 52 B packet fixed in `13a-2` (layout below and in
  `multiplayer/02_TRANSPORTE_ENET.md` §5.4): `tipo` u8 (0x05, offset 0),
  `version_protocolo` u16 little-endian (offset 1, `PROTOCOL_VERSION` = 1), `token`
  16 B (offset 3), `slot_solicitado` u8 (offset 19), `nombre` 32 B (offset 20: at most
  31 UTF-8 bytes and a NUL terminator, zero padding; empty, control characters and
  invalid UTF-8 are rejected).
- `PKT_CONEXION` reply is the 3 B packet fixed in `13a-2`: `tipo` u8 (0x05, offset 0),
  `estado` u8 (offset 1: 0 accepted, 1 `VERSION_INCOMPATIBLE`, 2 `TOKEN_INVALIDO`,
  3 `HOST_LLENO`, 4 `NOMBRE_INVALIDO`, 5 `TIMEOUT`), `slot_asignado` u8 (offset 2:
  1..=9 on acceptance, 0 otherwise). Both packets use channel 0.
- An incompatible protocol version is rejected with a clear reason.
- The host checks the token **before** assigning a player slot.
- The name is truncated to 31 bytes; empty names, names with control characters
  and invalid UTF-8 are rejected.
- If there is no slot: temporary rejection with reason `HOST_LLENO`; the client may
  retry.
- If the token does not match: rejection `TOKEN_INVALIDO`; no session information
  is revealed. The token comparison is constant-time.

## 3. Session token

- **128 bits** generated with the system CSPRNG when the session is created:
  - the `getrandom` crate (0.2.x) — on Windows it uses the OS generator
    available on Windows 7 (no Windows 10-only API; checked by the import gate),
    on Linux `getrandom(2)` or `/dev/urandom`.
- **Forbidden:** any non-cryptographic PRNG (the simulation PRNG, `Instant`,
  timestamps).
- It is stored only in the host's memory and shown to the host to share through an
  external channel (text, private chat, voice).
- The client sends it once in `PKT_CONEXION`, over the reliable channel.
- It is **never** included in `PKT_INPUT`, `PKT_SNAPSHOT`, `PKT_EVENTO` or in
  discovery broadcasts, and **never** written to a log (the `Debug` impl of the
  token type prints `Token(..)`).
- The token identifies the session and authorises entry; it does not identify the
  player permanently or replace an account.

### Invite code

- It is a short, readable code that **identifies** a session; it does not
  authenticate.
- It is not derived from the token and does not allow rebuilding it.
- If LAN discovery exists in the future, the beacon may carry the session code,
  map, version and number of players, but **never** the token.
- In v1 the main method is sharing IP/port and token manually.

## 4. No encryption in v1 — real limitations

No TLS, DTLS or own encryption is implemented. Consequences that must be clear in
the UI and in the documentation:

- Traffic travels in the clear; it can be observed on the local network, in Radmin
  or on the Internet.
- The token can be captured by anyone observing the handshake and reused.
- There is no protection against host or client impersonation.
- There is no anti-cheat or client integrity.
- The trust model is **LAN/Radmin with known people**.
- Opening the UDP port on the Internet exposes the session to probes; a long token
  is recommended, and do not publish the IP.
- No protection that does not exist is claimed. Encryption and strong
  authentication are F-10.

## 5. Visible rejections and errors

| Reason | Suggested message | Retry? |
|---|---|---|
| `VERSION_INCOMPATIBLE` | "Different game version" | No, update |
| `TOKEN_INVALIDO` | "Wrong session token" | Yes, fix the token |
| `HOST_LLENO` | "Session full; try again in a few seconds" | Yes |
| `TIMEOUT` | "The host does not respond" | Yes |
| `PUERTO_OCUPADO` | "Could not open port 27015" | Change port |
| `HOST_CERRADO` | "The host closed the match" | No |

Messages are shown in the multiplayer menu (`12c`), not only on the console.

## 6. Timeouts and retries

- ENet connection: 5 s; if there is no connect event, abort and show `TIMEOUT`.
- Handshake: 5 s to receive the response; otherwise disconnect.
- Peer timeout: 5,000 ms, configured explicitly by `13a-2` (`PEER_TIMEOUT_MS`).
- Manual retry; at most 3 consecutive attempts with a 2 s wait.
- Orderly disconnection: request the disconnect and wait 3 s before resetting the
  peer.
- No automatic retry loop; the host is not hammered.

## 7. Basic reconnection (`13g`)

- The host reserves the slot of the disconnected player for **30 s** (provisional,
  H-10).
- The player reconnects with the **same token** and the same name.
- If the reservation is still alive, they recover their slot and session state.
- If the reservation expired, they enter as a new player if there is room.
- If the round is active, they enter as a spectator until the start of the next
  round; they do not appear mid-round with an advantage.
- If the host closed the match, there is no reconnection: the session ended.
- No host migration (D-21).

```text
DISCONNECTED → 30 s reservation → RECONNECTING → PLAYING | SPECTATOR
                    └── expires → slot free
```

## 8. Direct Internet and port forwarding

Steps documented for the user:

1. Open UDP 27015 on the router towards the host's local IP.
2. Allow the application in the Windows/Linux firewall.
3. Share the public IP and port with the token over a private channel.
4. Check with `ping`/`tracert` whether there is a response; ICMP ping may be
   blocked and is not conclusive.
5. If the ISP uses CGNAT, port forwarding does not work; use Radmin or LAN.

UPnP, NAT-PMP, PCP and STUN are not implemented. The port is not opened
automatically. It is not promised to work on every network.

## 9. Radmin

- Treated as a virtual LAN: same IP/port, same handshake.
- Documented as the recommended solution when there is no public IP.
- Radmin RTT and loss are measured in V-08; no values are assumed.
- No special configuration is needed in the game.

## 10. Operational security

- Do not publish the token in screenshots, videos or repositories.
- The token is regenerated when a new session is created.
- A compromised token allows entry while the session is alive; the host may close
  the session and create another.
- The token is not saved to disk by default. If it is saved, it must be an
  explicit and documented decision.

## 11. Tests

- V-01: 2 players on LAN with manual IP.
- V-08: Radmin, RTT and loss.
- V-09: Internet with port forwarding.
- V-11: disconnection and reconnection inside and outside the 30 s window.
- Rejections: different version, wrong token, full host, busy port.
- Check that the token does not appear in logs or broadcasts (a test greps the
  log output of a full handshake).
- Fuzz target `fuzz_decode_connection` never panics.

## 12. Related documents

- `multiplayer/02_TRANSPORTE_ENET.md` — peers, channels and `PKT_CONEXION`.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — validation and events.
- `multiplayer/06_PRUEBAS_Y_RENDIMIENTO.md` — milestones V-01…V-13.
- `tareas/fase3/13a-2_host_peers.md`, `tareas/fase3/13g_reconexion.md`.
- `tareas/fase2/12c_menu_multiplayer.md`.
