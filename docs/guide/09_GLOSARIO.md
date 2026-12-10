# 09_GLOSARIO — OpenStrike vocabulary

> Terms used in the guide. If a document introduces a new term, it must be added
> here or defined in its context.

---

## Game and code

| Term | Meaning |
|---|---|
| **OG** | Original OpenStrike design: identity, systems and values that are not simplified |
| **pmove** | Own player movement, in `physics/pmove.rs` (legacy: `src/physics/pmove.c`) |
| **Tick** | Fixed simulation step; 64 per second |
| **Accumulator** | Pattern of `main.rs` that runs fixed ticks and renders with alpha |
| **Alpha** | Remaining tick fraction used to interpolate the local render |
| **Bhop** | Bunny hop; grace window and air strafe with a wish-speed limit |
| **Step-up** | Automatic climb of steps up to `SV_STEPSIZE` (18 u in `06`; see PD-1) |
| **Coyote time** | Margin of ticks to jump after leaving the ground |
| **Jump buffer** | Margin of ticks that remembers a jump pressed before landing |
| **Golden trace** | Output recorded from the frozen C code that the Rust port must reproduce (`tests/data/*_golden.json`); the oracle of parity, never edited |
| **Parity gate** | The set of checks of `M-9` that prove the Rust game behaves like the C one |
| **Hull pass** | The second collision pass of `HULL-1` (`D-50`): the player box as a box (corners, slope limit, ledge, head, fast fall, step clearance) layered on the frozen C tick |
| **`hull_pass`** | `PhysPlayer` flag; when `false` the tick is the C tick bit for bit (golden/hash tests), when `true` (default) ledge support and head collision are on |
| **Rim support** | Standing on a ledge until the axis is `FLOOR_SUPPORT_RADIUS` (15 u) past its edge |
| **Walkable slope** | A floor face with `normal.y >= 0.7` (about 45°); steeper faces are walls |
| **Candidate cap** | `BLOCK_MAX_CANDIDATES = 1024`: the most triangles `block_walls` examines per tick |
| **Executor** | The agent (often a smaller model) that runs one task by following `11_GUIA_EJECUTOR.md` |
| **Mutation check** | Disabling the code under test to confirm that its test fails |
| **Waypoint** | Node of the bot navigation graph |
| **A\*** | Path-search algorithm over waypoints |
| **Bomb site** | AABB zone where the C4 can be planted |
| **Buy zone** | AABB zone where buying is allowed |
| **Freeze time** | Initial round phase without movement |
| **Buy time** | Buying window at the start of the round |
| **Golden trace** | A recorded sequence of states produced by the validated C build, used to prove the Rust port behaves the same |
| **Parity** | Rust output equals the golden trace within `1e-3` per component |

## Rust and build

| Term | Meaning |
|---|---|
| **Core crate** | `openstrike-core`: safe, deterministic game logic; `#![forbid(unsafe_code)]` |
| **App crate** | `openstrike`: binary with SDL2/OpenGL/audio/ENet glue; the only place with `unsafe` |
| **`unsafe` glue** | The small, commented `unsafe` blocks in `platform/gl.rs` and FFI wrappers |
| **Pinned nightly** | A dated nightly compiler fixed in `rust-toolchain.toml` |
| **`build-std`** | Cargo `-Zbuild-std`: compiles the standard library from source; required for the Tier 3 Windows 7 targets |
| **Tier 3 target** | A Rust target with no official guarantees and no precompiled standard library |
| **Win7 target** | `x86_64-win7-windows-gnu` (MinGW) — the Windows release target |
| **Import gate** | CI check that no Windows 8/10-only API is imported by the Windows build |
| **Wine smoke** | Running the headless tests of the Windows build under Wine (proves it starts; not Windows 7) |
| **Miri** | Rust interpreter that detects undefined behaviour in tests |
| **Fuzzing** | `cargo fuzz` with random inputs against parsers; must never panic |
| **`CountingAlloc`** | Test-only global allocator that counts heap allocations to prove the tick allocates nothing |
| **`FixedVec` / `FixedStr`** | Fixed-capacity containers without heap allocation |
| **`libm`** | Pure-Rust maths crate used for deterministic trigonometry |
| **cargo-deny** | Tool that checks licences, advisories and banned crates |

## Render and assets

| Term | Meaning |
|---|---|
| **VBO** | Vertex Buffer Object; geometry uploaded to the GPU |
| **GLSL 1.20** | Shader version compatible with OpenGL 2.1 |
| **Vertex-baked lightmap** | Lighting baked per vertex/face into the map |
| **Draw call** | A draw call; hard budget 150 per frame |
| **MD2** | Quake II animated model format, used for players |
| **`image` crate** | Pure-Rust image decoder (PNG only here); replaces `stb_image` |
| **SDL2_mixer** | Audio library; 32 channels maximum |
| **SDL2_ttf** | Text library for HUD and menus |

## Network

| Term | Meaning |
|---|---|
| **Host** | Player that simulates the world and validates actions |
| **Client** | Player that sends input, predicts and receives snapshots |
| **Peer** | ENet connection; not the same as a player |
| **`rusty_enet`** | Rust port of ENet 1.3.18 used as the transport |
| **Snapshot** | Periodic world state sent by the host |
| **InputCmd** | Client input command; 17 B according to `06` |
| **Prediction** | Local simulation of the own player before confirmation |
| **Reconciliation** | Correction of the prediction using the host state |
| **Interpolation** | Smoothing of remote players between snapshots |
| **lastInputTick** | Last input tick processed by the host for a client |
| **Server tick** | Simulation clock of the host |
| **Deduplication window** | Range of ticks in which repeated events are discarded |
| **Late event** | Action that arrives outside the window and is discarded |
| **Lag compensation** | Reconstructing the past to validate shots; out of v1 |
| **Interest management** | Sending only what is relevant to each client; future |
| **Delta compression** | Sending differences between snapshots; future |
| **NAT punch** | Opening a path between two clients behind a NAT; future |
| **Port forwarding** | Manual UDP 27015 redirection on the router |
| **Radmin** | Remote-desktop VPN used as a virtual network for testing |
| **CSPRNG** | System cryptographic random number generator |
| **Session token** | 128-bit secret that authenticates the session |

## Process

| Term | Meaning |
|---|---|
| **Executable task** | Unit of work assignable to one session; one `.md` file |
| **Subtask** | Independent task created by splitting a large one |
| **Dependency** | Task that must be ✅ before another can start |
| **Acceptance criterion** | Verifiable condition to consider a task finished |
| **CI-first** | Compilation/tests are verified on GitHub Actions |
| **Installable build** | Folder `C:\Users\A\Proyectos\openstrike-juego\<date_run-id>` with the artifact |
| **D-xx** | Registered design decision |
| **PD-xx** | Open decision waiting for the user |
| **H-xx** | Hypothesis to validate |
| **F-xx** | Future improvement (in `07`) **or** audit finding (in `03`, "F-21…") — the context says which |
| **R-xx** | Item retired from earlier audits |
| **V-xx** | Validation milestone |
| **REL-xx** | Release/distribution task |
| **I-xx** | Infrastructure task |
| **M-xx** | Rust migration task |
| **VER-xx** | Versioning task |
| **VERSION** | One-line version file at the root of the guide, the repo and the builds folder |
| **GUIDE_VERSION** | Repo file with the guide version the repo last followed |
| **BUILD.json** | Manifest inside every downloaded build folder |
| **Layout version** | Integer in `C:\Users\A\Proyectos\openstrike-juego\VERSION` describing the folder layout |
| **W7-1** | Manual Windows 7 verification task |

---

## Legacy name map (C → Rust)

The Rust code uses English identifiers. This table maps the Spanish C names that
appear in `legacy-c/`, in old commits and in the task files to their Rust
equivalents. Modules are relative to `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src` unless marked *(app)*.

| Legacy C | Rust |
|---|---|
| `phys_tick`, `PhysPlayer`, `PhysInput` | `physics::pmove::tick`, `PhysPlayer`, `PhysInput` |
| `en_suelo`, `agachado`, `caminando` | `on_ground`, `crouched`, `walking` |
| `saltar`, `saltar_held`, `agacharse`, `caminar` | `jump` (edge), `jump_held`, `crouch`, `walk` |
| `coyote_ticks`, `jump_buffer_ticks`, `ticks_en_suelo` | `coyote_ticks`, `jump_buffer_ticks`, `ticks_on_ground` |
| `collision_detectar_suelo` / `FloorHit` | `collision::detect_floor` / `FloorHit` |
| `collision_bloquear_pared` | `collision::block_walls` |
| `collision_intentar_step_up` | `collision::try_step_up` |
| `ray_triangulo` | `collision::ray_triangle` |
| `Map`, `MapVertex`, `MapFace`, `ZoneAABB`, `SpawnPoint` | `map::Map`, `MapVertex`, `MapFace`, `ZoneAabb`, `SpawnPoint` |
| `map_cargar` | `Map::load` / `Map::from_json_bytes` |
| `zone_contiene`, `zone_es_bomb_site_a/b` | `zones::contains`, `zones::is_bomb_site_a/b` |
| `zone_puede_comprar_ct/t`, `zone_spawn_ct/t` | `zones::can_buy_ct/t`, `zones::spawn_ct/t` |
| `WaypointGraph`, `wp_mas_cercano`, `wp_buscar_camino` | `waypoints::Graph`, `nearest`, `find_path` |
| `renderer_*`, `texturas_*` *(app)* | `Renderer::*`, `Textures::*` |
| `audio_init/cargar_wav/reproducir/shutdown` *(app)* | `Audio::new / load_wav / play / drop` |
| `ArmaID`, `ARMA_AK47`, `DatosArma`, `arma_datos` | `WeaponId`, `WeaponId::Ak47`, `WeaponData`, `weapon_data` |
| `raycast_bala`, `ResultadoRaycast` | `weapons::raycast::raycast_bullet`, `RaycastHit` |
| `dano_calcular` | `weapons::damage::calculate` |
| `disparo_calcular_direccion` | `weapons::recoil::shot_direction` |
| `recarga_iniciar/tick/cancelar` | `weapons::reload::start / tick / cancel` |
| `Salud`, `salud_aplicar_dano`, `respawn` | `game::health::Health`, `apply_damage`, `respawn` |
| `Granada`, `GRANADA_HE` … | `game::grenades::Grenade`, `GrenadeKind::He` … |
| `FASE_FREEZE/COMPRA/ACTIVA/POST` | `RoundPhase::{Freeze, Buy, Active, Post}` |
| `DINERO_*`, `BONUS_*` | `economy::START_MONEY`, `MAX_MONEY`, `WIN_BONUS`, … |
| `JugadorSesion` | `net::session::SessionPlayer` |
| `InputCmd`, `TipoPaquete`, `PKT_SNAPSHOT` … | `net::protocol::InputCmd`, `PacketType`, `PacketType::Snapshot` … |
| `net_enviar_fiable`, `net_enviar_tiempo_real`, `net_poll` | `Transport::send_reliable`, `send_realtime`, `poll` *(app)* |
| `JugadorRemoto`, `remoto_pose_en` | `net::remote::RemotePlayer`, `pose_at` |
| `HudState`, `hud_dibujar`, `killfeed_add` | `HudState`, `Hud::draw`, `KillFeed::add` *(app)* |
| `StatsJugador` | `stats::PlayerStats` |
| `/* TUNING */` | `// TUNING` (same meaning: provisional value) |
