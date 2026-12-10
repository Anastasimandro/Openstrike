# 00_CONTEXTO — OpenStrike

> Identity and scope document. Every agent must read it before interpreting
> any requirement. Concrete gameplay values live in `06_REFERENCIA_GAME.md`;
> this document does not duplicate them.

---

## 1. What OpenStrike is

An open-source multiplayer tactical shooter that aims for the *feel* of CS:GO
with a visual quality between CS 1.6 and CS:Source, closer to Source. It is
designed for modest 2010 hardware, portable distribution, and running without
an installer, without administrator rights, without mandatory accounts,
without telemetry and without ads.

It is not a copy of CS:GO. It is an independent game with its own code,
models, textures, sounds and maps. No Valve assets are used.

**Vision:** fill a gap that no active project fills — a portable native
executable for Windows and Linux, 2010 hardware as the target, CS:GO feel,
GPLv3 open source, and multiplayer with no mandatory dependency on external
servers.

**Implementation language: Rust.** The first ~4,300 lines were written in C99
(frozen in `legacy-c/`). The project migrates to Rust to remove whole classes
of memory errors, because **all code is written by AI agents and no human
reviews it line by line** — the compiler must do that review. See `D-32`.

---

## 2. Invariants that are not negotiable

Any task that contradicts one of these points must stop and ask. Simpler
alternatives are not substituted for the original systems.

| Area | Invariant |
|---|---|
| Genre | Tactical FPS, pace and feel close to CS:GO |
| Visual | Between CS 1.6 and CS:Source, closer to Source |
| Assets | Own code, models, textures, sounds and maps; nothing from Valve |
| Language | **Rust** (pinned nightly, edition 2021); no C++; no new C in game code |
| Window/input | SDL2 (through the `sdl2` crate) |
| Graphics | OpenGL 2.1 and GLSL 1.20; no VAOs, no UBOs, no GL 3+ |
| Network | ENet 1.3.18 wire protocol, through the `rusty_enet` crate |
| Audio | SDL2_mixer (through `sdl2`'s `mixer` feature) |
| Images | PNG decoded with the pure-Rust `image` crate (replaces `stb_image`) |
| Movement | Own `pmove` with functional parity to the validated C version |
| License | GPLv3 in every new file |
| Hardware | Intel i3-330M, GeForce 310M 512 MB, 4 GB RAM |
| Performance | 60 FPS target on that hardware |
| Platforms | **Windows 7 SP1 x64 and newer, Linux x64** |
| Distribution | Portable ZIP; no installer, admin rights, accounts, telemetry or ads |
| Game modes | Offline and multiplayer with no mandatory external servers |
| Build authority | GitHub Actions builds, tests and packages everything |

### Hardware budget

- GPU: 16 shaders, 512 MB VRAM. Textures ≤ 512×512, `GL_NEAREST`, no normal
  maps or TBN in v1.
- CPU: dual-core i3-330M. Physics at 64 Hz; **no heap allocation in the game
  loop**; fixed arrays with compile-time maxima.
- RAM: 4 GB. The whole map lives in one heap block allocated once at load
  (`Box<Map>`), never on the stack (a `Map` is ~2.3 MB; stack overflow risk).
- Draw calls: hard budget of 150 per frame; today the map is drawn in 1.
- Audio: at most 32 simultaneous channels; positioning only on active sounds.

The full golden rule and code prohibitions are in `AGENTS.md`.

---

## 3. Functional scope that must be preserved

The guide must allow implementing, without cuts:

- Movement, physics, collisions, ramps, step-up, crouching and bhop.
- 30 weapons in the original scope, implemented according to the `06` enum:
  31 firearms plus the knife (32 weapons), with damage, penetration, recoil,
  spread, reload, inventory and weapon switching. The C4 is objective
  equipment, not a weapon.
- HE, flash, smoke, molotov, incendiary and decoy grenades.
- Economy, rounds, buying, C4, objectives and victory conditions.
- Bots with navigation, vision, shooting, cover and round behaviour.
- Spectator, radio and local statistics.
- HUD, radar, kill feed, scoreboard, timer, menus and settings.
- Five maps: Inferno, Mirage, Nuke, Overpass and Vertigo.
- Multiplayer for up to 10 real players, with an authoritative host, LAN,
  Radmin and direct Internet connection.
- Complete offline play and multiplayer without mandatory external servers.
- Portable packaging for Windows and Linux.

Details of each system live in `sistemas/`; the implementation order is in
`02_TAREAS.md` and `tareas/00_ORDEN_IMPLEMENTACION.md`.

---

## 4. Out of scope for v1

Not requirements of the first version, but recorded as future improvements in
`07_DECISIONES.md`:

- Dedicated server independent of the client.
- Host migration.
- NAT punchthrough, UPnP, NAT-PMP, PCP, STUN and external signalling.
- Discovery server, server list and remote room codes.
- Traffic encryption, strong authentication and anti-cheat.
- Integrated voice, replays, demos and broadcast spectator.
- More than 10 players.
- Lag compensation, extrapolation and delta compression.
- Dropping and picking up weapons (8f) is deferred to v1.1 unless a later
  decision raises it to a v1 requirement.

---

## 5. Success criteria

OpenStrike v1 is considered built when:

1. It builds cleanly in CI for Windows 7+ and Linux, with
   `cargo clippy -- -D warnings` and no `unsafe` in the core crate
   (`C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`).
2. Offline play allows completing a match with bots on all five maps.
3. Multiplayer allows 10 real players on LAN/Radmin with smooth movement,
   reliable shots and coherent rounds.
4. Direct Internet connection works with documented port forwarding.
5. Basic reconnection does not block the match.
6. The 60 FPS target is kept on the reference hardware, with CPU, RAM, VRAM
   and traffic measured.
7. The portable ZIP works without an installer or administrator rights,
   **including on a real Windows 7 SP1 machine** (task `W7-1`).
8. There are no Valve assets and no proprietary dependencies.
9. The documentation lets an AI execute one task per session without
   reconstructing decisions.

Performance criteria are targets; thresholds that have not been measured are
marked as provisional in `08_HIPOTESIS_PRUEBAS.md`.

---

## 6. Real stack and repository state

The code lives in `C:\Users\A\Proyectos\Openstrike` (GitHub: `Anastasimandro/Openstrike`). The verified
code map is in `03_CODIGO_MAP.md`.

| Component | Choice | State |
|---|---|---|
| Language | Rust, pinned nightly + `build-std` for the Windows 7 target | **Migration done up to `M-9`**; `M-10` and `W7-1` open; phases 2–4 authorised (`D-49`) |
| Window/input | SDL2 2.28.x (`sdl2` crate; Windows libs vendored) | Legacy C: integrated; Rust: done (`M-7`, `M-9`) |
| Render | OpenGL 2.1 + GLSL 1.20 (`gl` crate) | Legacy C: integrated; Rust: done (`M-7`) |
| Physics | Own `pmove` | Legacy C: 5a/5b/5c closed; Rust: done (`M-5`, `M-6`, `M-6d`, `HULL-1`) |
| Maps | Own JSON + zones + waypoints (`serde_json`) | Legacy C: test room; Rust: done (`M-4`) |
| Images | `image` crate (PNG only) | Legacy C used `stb_image`; Rust: done (`M-7`, PNG textures with a checkerboard fallback) |
| Audio | SDL2_mixer | Legacy C: 6a done; Rust: done (`M-8`, `6b`) |
| Text/HUD | SDL2_ttf + own HUD | Done: text `7a-1`, shapes `7a-2`, basic HUD `7b`; radar, timer and menus pending |
| Network | `rusty_enet` 0.4.x (ENet 1.3.18) | Pending (13a) |
| CI | GitHub Actions | Legacy: Linux/Windows C build; Rust pipeline: `M-1`/`M-2` |
| Local toolchain | Not installed | Verification is CI-first |

Do not assume the code map is current: **the real code always wins**. Any task
that modifies code must update `03_CODIGO_MAP.md`.

---

## 7. Design principles

1. **Host authority:** the host simulates; the client predicts and reconciles.
2. **Simple transport:** ENet solves reliability, sequencing and fragmentation.
   No second ENet is built.
3. **Small real-time packets:** input and snapshots are small and frequent;
   large reliable messages are fragmented by ENet and have their own limit.
4. **No blocking:** the game never waits for an old snapshot to continue.
5. **No magic:** every parameter has a normative source and a state
   (decision, hypothesis or future work).
6. **One task per session:** the agent does not move ahead or change the
   architecture on its own initiative.
7. **Living documentation:** every task updates the status and the code map.
8. **Safe core, thin unsafe shell:** game logic is safe, deterministic Rust in
   `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the only `unsafe` is the platform glue (OpenGL, FFI) in `C:\Users\A\Proyectos\Openstrike\crates\openstrike`.
9. **Reproducible builds:** pinned toolchain, committed `Cargo.lock`,
   `--locked` in CI, pinned and checksummed external binaries.

---

## 8. Related documents

- `01_FLUJO_AGENTE.md`: how the agent works, permissions and session cycle.
- `02_TAREAS.md`: task board and backlog index.
- `03_CODIGO_MAP.md`: real map of the repository.
- `04_REFERENCIA_C99.md`: Rust rules: memory, `unsafe`, determinism, serialization.
- `05_REFERENCIA_LIBS.md`: crates, SDL2, OpenGL, toolchain and CI.
- `06_REFERENCIA_GAME.md`: protected gameplay values and base format.
- `07_DECISIONES.md`: decisions, hypotheses, future work and open decisions.
- `08_HIPOTESIS_PRUEBAS.md`: what remains to be measured and how.
- `09_GLOSARIO.md`: shared vocabulary and legacy-name map.
- `sistemas/`: behaviour per system.
- `multiplayer/`: single network specification.
- `tareas/`: one executable task per file.
