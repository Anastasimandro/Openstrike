// Copyright (c) 2026 OpenStrike Project
// main.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! `OpenStrike` game binary: the 64 Hz loop, the input and the glue (`M-9`).
//!
//! This is the port of `legacy-c/src/main.c` and it keeps its sequence: the
//! window and the GL context first, then the renderer, the map, the textures
//! and the audio, then the player. Every frame polls the events, feeds the
//! accumulator (`15.625 ms` per tick, clamped at `250 ms`) and runs as many
//! ticks as it owes before drawing once.
//!
//! The jump key is an **edge** owned here: [`InputState`] raises `jump_edge`
//! on the press and [`Simulation::tick`] clears it right after the physics
//! tick, so two ticks in one frame cannot jump twice — the bhop nerf of task
//! `3-b` lives in that order, exactly as in the C code.
//!
//! Nothing here allocates per frame or per tick, and the log file is written
//! only at start-up and on a crash (`D-40`).

// A release build on Windows is a GUI application: without this attribute the
// linker opens a console next to the game (finding A.7).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![deny(unsafe_code)]
#![warn(
    missing_docs,
    rust_2018_idioms,
    clippy::all,
    clippy::cargo,
    clippy::nursery,
    clippy::pedantic
)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::module_name_repetitions,
    clippy::multiple_crate_versions,
    // Whether a small accessor is `const` is not part of the `M-9` contract and
    // the answer differs between nightlies, as in `renderer/mod.rs`.
    clippy::missing_const_for_fn
)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::{Keycode, Mod};
use sdl2::mouse::MouseButton;
use sdl2::video::SwapInterval;

use openstrike::frame_stats::{FramePacer, FrameStats, StackText};
use openstrike::platform::audio::Audio;
use openstrike::platform::file_log;
use openstrike::platform::gl;
use openstrike::platform::window::Window;
use openstrike::renderer::debug_panel;
use openstrike::renderer::hud::Hud;
use openstrike::renderer::remote::{RemoteLayer, RemotePlaceholder, MAX_REMOTE_PLACEHOLDERS};
use openstrike::renderer::viewmodel::ViewModel;
use openstrike::renderer::{Camera, Renderer};
use openstrike::telemetry::{FrameSample, Telemetry, TelemetryConfig};
use openstrike_core::hud_state::HudState;
use openstrike_core::map::Map;
use openstrike_core::math::{cos_deg, sin_deg, Vec3};
use openstrike_core::net::client_input::LocalInput;
use openstrike_core::net::protocol::{
    INPUT_FLAG_CROUCH, INPUT_FLAG_FIRE, INPUT_FLAG_JUMP, INPUT_FLAG_RELOAD, INPUT_FLAG_WALK,
};
use openstrike_core::net::validate::fire_interval_ticks;
use openstrike_core::physics::{Broadphase, PhysInput, PhysPlayer};
use openstrike_core::settings::{Action, Key as BoundKey, Settings, SETTINGS_PATH};
use openstrike_core::types::{TICK_DT, TICK_RATE};
use openstrike_core::weapons::inventory::{Inventory, Slot};
use openstrike_core::weapons::recoil::Recoil;
use openstrike_core::weapons::shot::{PracticeTarget, Shooter, Trigger};
use openstrike_core::weapons::WeaponId;
use openstrike_net::match_loop::{self, ClientMatch, HostMatch, TICK_US};
use openstrike_net::ClientState;

// The UI modules live in `src/ui/`. The binary crate owns them with path
// attributes, so the library root stays untouched.
#[path = "ui/menu.rs"]
mod menu;
#[path = "ui/menu_scene.rs"]
mod menu_scene;
#[path = "ui/multiplayer_screen.rs"]
mod multiplayer_screen;
#[path = "ui/settings_screen.rs"]
mod settings_screen;
#[path = "ui/state.rs"]
mod state;
#[path = "ui/theme.rs"]
mod theme;

/// Map of the offline match, loaded only when `Menu` transitions to `Game`.
const TEST_ROOM: &str = "assets/maps/sala_prueba.json";

/// Frames that are not measured: shader, texture and driver warm-up.
const WARM_UP_FRAMES: u32 = 30;

/// Frames after which a missing vsync may be inferred from the frame times.
const FORCED_LIMITER_AFTER: u32 = 150;

/// Average frames shorter than this fraction of a refresh mean that nothing
/// holds the frame rate, so the loop holds it itself.
const UNHELD_FRACTION: f32 = 0.7;

/// One tick in milliseconds (`1000 / 64`), the `TICK_MS` of `main.c`.
const TICK_MS: f64 = 15.625;

/// Longest frame the accumulator accepts, in milliseconds.
///
/// The clamp is the anti spiral of death of `main.c`: a breakpoint, a desktop
/// switch or a stalled driver must not queue thousands of ticks.
const MAX_FRAME_MS: f64 = 250.0;

/// Pitch limit in degrees (`PITCH_MAX`): the view stops looking further.
const PITCH_MAX: f32 = 89.0;

/// Smallest wish length that counts as movement (`MIN_WISH_LENGTH`).
const MIN_WISH_LENGTH: f32 = 0.001;

/// Ticks the headless self-test runs (`10 s` at 64 Hz).
const SELFTEST_TICKS: u32 = 10 * TICK_RATE;

/// Game version, the `VERSION` file of the repository (`10_VERSIONES.md`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Commit this build was made from; CI sets `OPENSTRIKE_GIT_COMMIT`.
const COMMIT: &str = match option_env!("OPENSTRIKE_GIT_COMMIT") {
    Some(value) => value,
    None => "unknown",
};

/// Pinned toolchain of `rust-toolchain.toml`; CI sets `OPENSTRIKE_TOOLCHAIN`.
const TOOLCHAIN: &str = match option_env!("OPENSTRIKE_TOOLCHAIN") {
    Some(value) => value,
    None => "unknown",
};

/// Asks NVIDIA Optimus to run the game on the discrete GPU instead of the
/// integrated one. On a laptop whose driver profile does not list the game, the
/// operating system starts it on the Intel graphics, which looks exactly like
/// a slow start and a low frame rate. The driver looks this exported name up in
/// the executable; it has no effect anywhere else.
#[cfg(windows)]
#[allow(unsafe_code, non_upper_case_globals)] // the driver looks the exact name up
#[no_mangle]
pub static NvOptimusEnablement: u32 = 1;

/// The AMD counterpart of [`NvOptimusEnablement`] (`PowerXpress`, Enduro).
#[cfg(windows)]
#[allow(unsafe_code, non_upper_case_globals)] // the driver looks the exact name up
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: u32 = 1;

fn main() {
    // The file first: a Windows release build has no console to write to.
    if !file_log::init() {
        let _ = env_logger::try_init();
    }
    file_log::install_panic_hook();
    let banner = banner();
    log::info!("{banner}");

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--version") {
        // The Wine gate of `M-2` runs this with no display: never touch SDL.
        println!("{banner}");
        return;
    }

    let result = if arguments.iter().any(|argument| argument == "--selftest") {
        selftest()
    } else if arguments.iter().any(|argument| argument == "--bench") {
        bench()
    } else {
        run()
    };
    if let Err(error) = result {
        // No console in a Windows release build, so the log carries the reason.
        log::error!("OpenStrike stopped: {error}");
        eprintln!("OpenStrike stopped: {error}");
        std::process::exit(1);
    }
}

/// One line with the version, the commit and the toolchain of this build.
fn banner() -> String {
    format!(
        "OpenStrike {VERSION} (commit {COMMIT}, toolchain {TOOLCHAIN}, core {})",
        openstrike_core::version()
    )
}

/// Opens the window and the audio device, then runs the loop until it exits.
///
/// The body is the init/shutdown sequence of `main.c`; splitting it would hide
/// the order the GL context and the audio device depend on.
#[allow(clippy::too_many_lines)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    // `sdl2::init` is reference counted, so this handle coexists with the one
    // `Window` keeps; the audio device needs one and the window owns its own.
    // Every phase of the start-up is timed and written to the log once, so a
    // slow start names its culprit (driver, audio device, fonts, …) instead of
    // being a feeling.
    let boot = Instant::now();
    let mut phase = Instant::now();
    let mut phases = StartupPhases::default();

    // Settings of `11`: a missing or corrupt file falls back to the defaults
    // and never prevents the game from starting.
    let mut settings = Settings::load(std::path::Path::new(SETTINGS_PATH));
    log::info!(
        "settings: {}x{}, fullscreen {}, vsync {}, master {}%, effects {}%",
        settings.width,
        settings.height,
        settings.fullscreen,
        settings.vsync,
        settings.master_volume,
        settings.effects_volume
    );

    let sdl = sdl2::init()?;
    phases.mark("sdl init", &mut phase);

    let mut window = Window::with_size("OpenStrike", settings.width, settings.height)?;
    phases.mark("window + GL context", &mut phase);
    window.load_gl();
    phases.mark("GL entry points", &mut phase);
    let (width, height) = window.size();
    let mut renderer = Renderer::new(width, height)?;
    phases.mark("renderer (shaders, fonts, 2D)", &mut phase);
    // `12a`: start in the menu with the light scene only. The complete game
    // map and its collision are loaded on the first transition to `Game`.
    let menu_map = Map::load(menu_scene::MENU_SCENE_PATH)?;
    let mut menu = menu_scene::MenuScene::new();
    renderer.load_map(&menu_map)?;
    phases.mark("menu scene textures + VBO", &mut phase);

    // Audio is optional (`D-39`): a disabled instance is a no-op, never a
    // failure, and a broken WAV only costs the sound (`F-36`).
    let mut audio = Audio::new(&sdl);
    phases.mark("audio device", &mut phase);
    if let Some(sound) = audio.load_wav("assets/sounds/test.wav") {
        let _ = audio.play(sound);
    }
    apply_audio_volume(&audio, &settings);
    phases.mark("audio test sound", &mut phase);

    let mut app_state = state::AppState::Menu;
    let mut main_menu = menu::MainMenu::new();
    // `12c`: the multiplayer screen sits over the menu scene; its host/client
    // sessions are polled once per frame without blocking the renderer.
    let mut multiplayer = multiplayer_screen::MultiplayerScreen::new();
    let mut game: Option<Simulation> = None;
    let mut net_host: Option<HostMatch> = None;
    let mut net_client: Option<ClientMatch> = None;
    let mut net_clock = Instant::now();
    let mut net_summary_enabled = false;
    let mut net_summary_clock = Instant::now();
    let mut remote_layer = RemoteLayer::new();
    let mut view_model = ViewModel::default();
    if let Err(error) = view_model.load() {
        log::warn!("first-person weapons disabled: {error}");
    }
    let mut input = InputState::default();
    let mut look = Look::default();
    let mut clock = Clock::new();
    // Eye of the tick before the last one; the camera is drawn between the two.
    let mut previous_eye = Vec3::ZERO;
    // The interface layer of `7b`: it reads the confirmed state and draws it
    // after the world frame, so the HUD is the last thing on the screen.
    let mut hud = Hud::new();
    // The settings screen of `11`: closed in game, toggled with ESC.
    let mut settings_screen = settings_screen::SettingsScreen::new();
    // The inventory of `8d` owns the slots and the ammo; health, money and the
    // round (`8e`, `10b`, `10a`) still come from the documented placeholder.
    let mut inventory = starting_loadout();
    // Offline shooting: the recoil of the trigger, the ticks until the next
    // shot and a dummy to hit while there are no bots.
    let mut recoil = Recoil::new(1, 0);
    let mut fire_cooldown = 0_u32;
    let mut trigger = Trigger::default();
    let mut dummy: Option<PracticeTarget> = None;
    let mut hud_state = HudState::stub();
    inventory.write_hud(&mut hud_state);
    let mut pump = window.event_pump()?;
    window.set_relative_mouse(false);
    phases.mark("input", &mut phase);
    log::info!(
        "menu scene '{}': {} vertices, {} faces, {} batches (budget {}), audio {}",
        menu_map.name.as_str(),
        menu_map.vertex_count,
        menu_map.face_count,
        renderer.batch_count(),
        menu_scene::MENU_SCENE_DRAW_CALL_BUDGET,
        if audio.is_enabled() { "on" } else { "disabled" }
    );

    // Frame-rate measurement and pacing (`frame_stats`). The swap interval the
    // driver reports decides whether the loop needs its own limiter; a driver
    // that claims a vsync it does not deliver is caught by the check below.
    let interval = window.swap_interval();
    let refresh_hz = window.refresh_rate();
    #[allow(clippy::cast_precision_loss)] // a refresh rate is far below 2^24
    let refresh_period_ms = 1_000.0 / refresh_hz as f32;
    let mut pacer =
        (interval == SwapInterval::Immediate).then(|| FramePacer::new(refresh_hz, Instant::now()));
    let mut limiter_forced = false;
    let mut stats = FrameStats::new();
    let mut frame_number: u32 = 0;
    let mut title_clock = Instant::now();
    log::info!(
        "swap interval {interval:?}, display {refresh_hz} Hz, frame limiter {}",
        if pacer.is_some() { "on" } else { "off" }
    );

    // Debug panel and CSV log (`F3`); nothing runs until it is opened or the
    // game was started with `--telemetry`.
    let mut notes = vec![
        format!("game: {}", banner()),
        format!("opengl: {}", gl::version_string()),
        format!("window: {width}x{height}, display {refresh_hz} Hz"),
        format!(
            "swap interval: {interval:?}, frame limiter {}",
            if pacer.is_some() { "on" } else { "off" }
        ),
        format!(
            "audio: {}",
            if audio.is_enabled() { "on" } else { "disabled" }
        ),
    ];
    notes.extend(phases.lines());
    let mut telemetry = Telemetry::new(TelemetryConfig {
        directory: file_log::executable_directory().join("telemetry"),
        autostart: std::env::args().any(|argument| argument == "--telemetry"),
        gpu_name: gl::renderer_string(),
        notes,
        probe_vram: true,
    });
    phases.finish(boot);

    let mut first_frame_logged = false;
    // What the previous frame measured; reported with the next frame time.
    let mut last_submit_ms = 0.0_f32;
    let mut last_render_ms = -1.0_f32;
    let mut running = true;
    while running {
        let mut menu_command: Option<menu::MenuAction> = None;
        let mut leave_match = false;
        for event in pump.poll_iter() {
            match event {
                Event::Quit { .. } => running = false,
                Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    repeat: false,
                    ..
                } => {
                    if settings_screen.rebinding().is_some() {
                        settings_screen.cancel_rebind();
                    } else if settings_screen.is_open() {
                        settings_screen.close();
                        save_settings(&settings);
                        apply_audio_volume(&audio, &settings);
                        window.set_relative_mouse(app_state.is_game());
                    } else if app_state.is_game() {
                        input.release_all();
                        settings_screen.open();
                        settings_screen.set_in_game(true);
                        window.set_relative_mouse(false);
                    } else if app_state.is_menu() && multiplayer.is_open() {
                        if multiplayer.escape() {
                            log::info!("menu: multiplayer screen closed");
                        }
                    } else if app_state.is_menu() && main_menu.credits_open() {
                        let _ = main_menu.close_credits();
                    }
                }
                Event::KeyDown {
                    keycode: Some(Keycode::Backspace),
                    repeat: false,
                    ..
                } if app_state.is_game() && !settings_screen.is_open() => leave_match = true,
                // Ctrl+V pastes into the focused multiplayer field.
                Event::KeyDown {
                    keycode: Some(Keycode::V),
                    keymod,
                    repeat: false,
                    ..
                } if app_state.is_menu()
                    && multiplayer.is_open()
                    && !settings_screen.is_open()
                    && keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) =>
                {
                    if let Some(text) = window.clipboard_text() {
                        multiplayer.paste(&text);
                    }
                }
                Event::KeyDown {
                    keycode: Some(Keycode::F3),
                    repeat: false,
                    ..
                } if app_state.is_game() && !settings_screen.is_open() => telemetry.cycle_mode(),
                Event::KeyDown {
                    keycode: Some(Keycode::F2),
                    repeat: false,
                    ..
                } if app_state.is_game() && !settings_screen.is_open() => {
                    net_summary_enabled = !net_summary_enabled;
                    net_summary_clock = Instant::now();
                    log::info!(
                        "net: summary log {}",
                        if net_summary_enabled { "on" } else { "off" }
                    );
                }
                Event::KeyDown {
                    keycode: Some(key),
                    repeat,
                    ..
                } => {
                    if settings_screen.is_open() {
                        handle_settings_key(
                            &mut settings_screen,
                            &mut settings,
                            &audio,
                            key,
                            repeat,
                        );
                    } else if app_state.is_game() {
                        if key == Keycode::R {
                            input.request_reload();
                        }
                        input.set_key(key, true, &settings.keys);
                    } else if app_state.is_menu() && multiplayer.is_open() {
                        handle_multiplayer_key(&mut multiplayer, key, repeat);
                    } else if app_state.is_menu() {
                        menu_command = handle_menu_key(&mut main_menu, key, repeat);
                    }
                }
                Event::KeyUp {
                    keycode: Some(key), ..
                } => {
                    if !settings_screen.is_open() && app_state.is_game() {
                        input.set_key(key, false, &settings.keys);
                    }
                }
                Event::MouseMotion {
                    x, y, xrel, yrel, ..
                } => {
                    if settings_screen.is_open() {
                        let (width, height) = renderer.size();
                        if settings_screen.drag(width, height, x, &mut settings) {
                            apply_audio_volume(&audio, &settings);
                        } else {
                            settings_screen.hover(width, height, x, y);
                        }
                    } else if app_state.is_game() {
                        input.add_mouse(xrel, yrel);
                    } else if app_state.is_menu() {
                        let (width, height) = renderer.size();
                        if multiplayer.is_open() {
                            multiplayer.hover(width, height, x, y);
                        } else {
                            let _ = main_menu.hover(width, height, x, y);
                        }
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    let (width, height) = renderer.size();
                    if settings_screen.is_open() {
                        let outcome = settings_screen.click(width, height, x, y, &mut settings);
                        apply_audio_volume(&audio, &settings);
                        if outcome != settings_screen::SettingsClick::Handled {
                            settings_screen.close();
                            save_settings(&settings);
                            leave_match = outcome == settings_screen::SettingsClick::MainMenu;
                            window.set_relative_mouse(app_state.is_game() && !leave_match);
                        }
                    } else if app_state.is_game() && !settings_screen.is_open() {
                        input.fire_held = true;
                    } else if app_state.is_menu() && multiplayer.is_open() {
                        match multiplayer.click(width, height, x, y) {
                            multiplayer_screen::MultiplayerClick::Paste => {
                                if let Some(text) = window.clipboard_text() {
                                    multiplayer.paste(&text);
                                }
                            }
                            multiplayer_screen::MultiplayerClick::CopyToken => {
                                if !window.set_clipboard_text(multiplayer.copy_token()) {
                                    log::warn!("menu: the clipboard refused the token");
                                }
                            }
                            multiplayer_screen::MultiplayerClick::Closed => {
                                log::info!("menu: multiplayer screen closed");
                            }
                            multiplayer_screen::MultiplayerClick::Handled => {}
                        }
                    } else if app_state.is_menu() {
                        menu_command = main_menu.click(width, height, x, y);
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    settings_screen.release();
                    input.fire_held = false;
                }
                Event::MouseWheel { y, .. } => {
                    if !settings_screen.is_open() && app_state.is_game() {
                        input.add_wheel(y);
                    }
                }
                // A key pressed while the window had the focus would stay down
                // forever otherwise.
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => input.release_all(),
                // A resolution change updates the projection of the world frame
                // and creates no GL resource (`11`). The menu layout is rebuilt
                // from the drawable size every draw, so the focus is kept.
                Event::Window {
                    win_event:
                        WindowEvent::SizeChanged(width, height) | WindowEvent::Resized(width, height),
                    ..
                } => renderer.resize(screen_dimension(width), screen_dimension(height)),
                _ => {}
            }
        }

        // `13e-1`: service the active match socket once per frame, outside the
        // 64 Hz tick and before any simulation step. The token is never logged.
        if app_state.is_game() && (net_host.is_some() || net_client.is_some()) {
            let now = elapsed_ms(&net_clock);
            if let Some(simulation) = game.as_ref() {
                if let Some(host) = net_host.as_mut() {
                    if let Err(error) = host.service(now, &simulation.map) {
                        log::warn!("match: host network error: {error}");
                        leave_match = true;
                    }
                }
                if let Some(client) = net_client.as_mut() {
                    if let Err(error) = client.service(now, &simulation.map, &simulation.broadphase)
                    {
                        log::warn!("match: client network error: {error}");
                        leave_match = true;
                    }
                }
            }
            if let Some(client) = net_client.as_ref() {
                if matches!(
                    client.state(),
                    ClientState::Disconnected
                        | ClientState::Rejected { .. }
                        | ClientState::TimedOut
                ) {
                    log::info!("match: host closed the connection; returning to menu");
                    leave_match = true;
                }
            }
        }

        if leave_match {
            // `12a`: back to the menu (Backspace or MAIN MENU), dropping the
            // game world and putting the light scene back in the renderer.
            if let Some(client) = net_client.as_mut() {
                let now = elapsed_ms(&net_clock);
                let _ = client.disconnect(now);
                log::info!("match: client session closed (slot {:?})", client.slot());
            }
            if net_host.is_some() {
                log::info!("match: host session closed");
            }
            net_host = None;
            net_client = None;
            let _ = app_state.apply(state::StateEvent::ReturnToMenu);
            game = None;
            renderer.load_map(&menu_map)?;
            input.release_all();
            look = Look::default();
            clock = Clock::new();
            main_menu.reset();
            multiplayer.close();
            window.set_relative_mouse(false);
            log::info!("state game -> menu");
        }

        // `12b`: the menu buttons act after the event batch, so Play can load
        // the match before this frame's ticks and Quit can end the loop cleanly.
        match menu_command {
            Some(menu::MenuAction::Play) => {
                // `12a`: Enter/Space on Play starts the offline match. The game
                // map is loaded here, never while the menu is running.
                let _ = app_state.apply(state::StateEvent::StartGame);
                let simulation = load_simulation(TEST_ROOM)?;
                renderer.load_map(&simulation.map)?;
                log::info!(
                    "state menu -> game: map '{}', {} vertices, {} faces, {} batches",
                    simulation.map.name.as_str(),
                    simulation.map.vertex_count,
                    simulation.map.face_count,
                    renderer.batch_count()
                );
                previous_eye = simulation.eye();
                dummy = Some(practice_target(&simulation));
                recoil = Recoil::new(1, 0);
                fire_cooldown = 0;
                game = Some(simulation);
                input.release_all();
                // Facing the dummy, which stands behind the CT spawn's view.
                look = Look {
                    yaw: 180.0,
                    pitch: 0.0,
                };
                clock = Clock::new();
                inventory = starting_loadout();
                hud_state = HudState::stub();
                inventory.write_hud(&mut hud_state);
                window.set_relative_mouse(true);
            }
            Some(menu::MenuAction::Multiplayer) => {
                // `12c`: the multiplayer screen opens over the menu scene.
                multiplayer.open(
                    settings.player_name.as_str(),
                    settings.port,
                    settings.last_ip.as_str(),
                    TEST_ROOM,
                );
                log::info!("menu: multiplayer screen opened");
            }
            Some(menu::MenuAction::Settings) => {
                // `12b`: the menu entry opens the settings screen of `11` over
                // the menu scene; Escape closes it and saves, as in Game.
                settings_screen.open();
                window.set_relative_mouse(false);
                log::info!("menu: settings screen opened");
            }
            Some(menu::MenuAction::Credits) => {
                // The overlay flag was set by `MainMenu::activate`.
                log::info!("menu: credits overlay opened");
            }
            Some(menu::MenuAction::Quit) => {
                log::info!("menu: quit requested");
                running = false;
            }
            None => {}
        }

        // The view follows the mouse on every frame, not on every tick: with a
        // vsync of 60 Hz and a tick of 64 Hz some frames run no tick at all, and
        // a view that only turned on ticks would stutter. The ticks that follow
        // read the same yaw the first of them used to receive, so the physics
        // sees no difference.
        if app_state.is_game() {
            look.apply_mouse(&mut input, &settings);
        }
        if app_state.is_menu() && multiplayer.is_open() {
            // `12c`: non-blocking poll of the host or client session. The
            // token is never logged, only shown in the panel to the host.
            multiplayer.service();
            let (host_ip, host_port) = multiplayer.host_endpoint();
            if !host_ip.is_empty() {
                log_host_endpoint_once(host_ip, host_port);
            }
            // `13e-1`: when the handshake is accepted, hand the session to the
            // match loop and enter `Game` on the same map.
            if let Some(handoff) = multiplayer.take_handoff() {
                match start_network_match(handoff, &mut renderer) {
                    Ok((simulation, host, client)) => {
                        let _ = app_state.apply(state::StateEvent::StartGame);
                        log::info!(
                            "state menu -> game: map '{}', {} vertices, {} faces, {} batches (multiplayer {})",
                            simulation.map.name.as_str(),
                            simulation.map.vertex_count,
                            simulation.map.face_count,
                            renderer.batch_count(),
                            if host.is_some() { "host" } else { "client" }
                        );
                        previous_eye = simulation.eye();
                        game = Some(simulation);
                        net_host = host;
                        net_client = client;
                        net_clock = Instant::now();
                        net_summary_clock = Instant::now();
                        input.release_all();
                        look = Look::default();
                        clock = Clock::new();
                        inventory = starting_loadout();
                        hud_state = HudState::stub();
                        inventory.write_hud(&mut hud_state);
                        if let Some(host) = net_host.as_ref() {
                            host.write_local_hud(&mut hud_state);
                        }
                        if let Some(client) = net_client.as_ref() {
                            client.write_local_hud(&mut hud_state);
                        }
                        window.set_relative_mouse(true);
                    }
                    Err(error) => {
                        log::warn!("match: hand-off failed: {error}");
                    }
                }
            }
        }

        let raw_ticks = clock.advance();
        // `12a`: the menu runs no tick at all; the 64 Hz accumulator only
        // drives the simulation while `Game` owns the frame.
        let ticks = if app_state.is_game() { raw_ticks } else { 0 };
        if app_state.is_menu() {
            menu.update(clock.frame_ms() / 1_000.0);
        }
        // The first frames pay for shader, texture and driver warm-up; they say
        // nothing about the steady rate.
        frame_number = frame_number.saturating_add(1);
        if frame_number > WARM_UP_FRAMES {
            stats.record(clock.frame_ms());
            // The warm-up frames pay for shader and driver start-up and say
            // nothing about the steady rate, so the panel skips them too.
            telemetry.push_frame(FrameSample {
                frame_ms: clock.frame_ms(),
                submit_ms: last_submit_ms,
                render_ms: last_render_ms,
                ticks,
            });
        }
        telemetry.refresh();
        if let Some(simulation) = game.as_mut() {
            if let Some(host) = net_host.as_mut() {
                // `13e-1` host loop: the local slot uses the same physics, the
                // remote slots use `InputQueues`; snapshots leave at 20 Hz.
                for _ in 0..ticks {
                    previous_eye = host.local_player().map_or(previous_eye, eye_of);
                    let reload = input.take_reload_edge();
                    let sample = local_input_sample(&input, look, reload);
                    let slot_request = input.take_slot_request();
                    let notches = input.take_wheel();
                    host.tick(
                        &simulation.map,
                        &simulation.broadphase,
                        elapsed_ms(&net_clock),
                        sample,
                    );
                    if let Some(weapon) = host.local_inventory().and_then(|i| i.active_weapon()) {
                        if trigger.pull(input.fire_held, weapon) && host.local_fire(&simulation.map)
                        {
                            trigger.fired();
                            view_model.shoot();
                        }
                    }
                    let empty = input.fire_held
                        && host.local_inventory().is_some_and(|i| i.magazine() == 0);
                    if reload || empty {
                        let _ = host.local_reload(&simulation.map);
                    }
                    if let Some(slot) = slot_request {
                        let _ = host.local_switch(&simulation.map, slot);
                    }
                    if notches != 0 {
                        let _ = host.local_cycle(&simulation.map, notches < 0);
                    }
                    input.clear_jump_edge();
                    host.write_local_hud(&mut hud_state);
                    if let Some(kill) = host.take_local_hit() {
                        hud_state.hit_marker.mark(kill);
                    }
                    let player = host.local_player();
                    let speed = player.as_ref().map_or(0.0, horizontal_speed);
                    let airborne = player.as_ref().is_some_and(|p| !p.on_ground);
                    hud_state.tick(speed, input.fire_held);
                    if let Some(hands) = host.local_inventory() {
                        view_model.tick(
                            hands.active_weapon(),
                            hands.reload_ticks_left(),
                            speed,
                            (look.yaw, look.pitch),
                            airborne,
                        );
                    }
                }
            } else if let Some(client) = net_client.as_mut() {
                // `13e-1` client loop: predict every 64 Hz tick, send input at
                // 30 Hz and queue reliable actions on channel 0.
                for _ in 0..ticks {
                    previous_eye = eye_of(client.local_player());
                    let reload = input.take_reload_edge();
                    let sample = local_input_sample(&input, look, reload);
                    let slot_request = input.take_slot_request();
                    let notches = input.take_wheel();
                    if let Some(weapon) = client.local_inventory().active_weapon() {
                        if trigger.pull(input.fire_held, weapon) && client.request_fire() {
                            trigger.fired();
                            view_model.shoot();
                        }
                    }
                    if reload || input.fire_held && client.local_inventory().magazine() == 0 {
                        let _ = client.request_reload();
                    }
                    if let Some(slot) = slot_request {
                        let _ = client.request_switch(slot);
                    }
                    if notches != 0 {
                        let _ = client.request_cycle(notches < 0);
                    }
                    client.tick(&simulation.map, &simulation.broadphase, TICK_US, sample);
                    input.clear_jump_edge();
                    client.write_local_hud(&mut hud_state);
                    let player = client.local_player();
                    let speed = horizontal_speed(&player);
                    let airborne = !player.on_ground;
                    hud_state.tick(speed, input.fire_held);
                    let hands = client.local_inventory();
                    view_model.tick(
                        hands.active_weapon(),
                        hands.reload_ticks_left(),
                        speed,
                        (look.yaw, look.pitch),
                        airborne,
                    );
                }
            } else {
                for _ in 0..ticks {
                    // The eye the previous tick left, for the interpolation below.
                    previous_eye = simulation.eye();
                    simulation.tick(&mut input, look);
                    // The inventory of `8d`: a slot key or one notch of the wheel asks
                    // for a switch, then the state machine counts the transition down.
                    if let Some(slot) = input.take_slot_request() {
                        let _ = inventory.request_switch(slot);
                    }
                    let notches = input.take_wheel();
                    if notches != 0 {
                        let _ = inventory.cycle(notches < 0);
                    }
                    inventory.tick();
                    if input.take_reload_edge() {
                        let _ = inventory.start_reload();
                    }
                    recoil.tick();
                    fire_cooldown = fire_cooldown.saturating_sub(1);
                    if let Some(target) = dummy.as_mut() {
                        target.tick();
                    }
                    let pulled = inventory
                        .active_weapon()
                        .is_some_and(|weapon| trigger.pull(input.fire_held, weapon));
                    if pulled && inventory.magazine() == 0 {
                        let _ = inventory.start_reload();
                    }
                    if pulled && fire_cooldown == 0 && inventory.consume_round() {
                        trigger.fired();
                        view_model.shoot();
                        fire_cooldown = inventory.active_weapon().map_or(0, fire_interval_ticks);
                        if let (Some(weapon), Some(target)) =
                            (inventory.active_weapon(), dummy.as_mut())
                        {
                            let shooter = Shooter {
                                id: 0,
                                eye: simulation.eye(),
                                yaw: look.yaw,
                                pitch: look.pitch,
                                speed: simulation.horizontal_speed(),
                                airborne: !simulation.player.on_ground,
                                crouched: simulation.player.crouched,
                            };
                            if let Some(damage) = target.take_shot(
                                weapon,
                                &shooter,
                                &mut recoil,
                                &simulation.broadphase,
                            ) {
                                hud_state.hit_marker.mark(!target.health.is_alive());
                                log::info!(
                                    "dummy hit ({:?}): {} damage, {} hp left",
                                    damage.zone,
                                    damage.damage,
                                    target.health.hp()
                                );
                            }
                        }
                    }
                    // The HUD reads the confirmed state: the crouch flag is the one the
                    // physics produced (`M-6`, `M-9`) and the weapon and the ammo are
                    // the ones of the inventory.
                    hud_state.crouched = simulation.player.crouched;
                    hud_state.tick(simulation.horizontal_speed(), input.fire_held);
                    inventory.write_hud(&mut hud_state);
                    view_model.tick(
                        inventory.active_weapon(),
                        inventory.reload_ticks_left(),
                        simulation.horizontal_speed(),
                        (look.yaw, look.pitch),
                        !simulation.player.on_ground,
                    );
                }
            }
        }

        // `13e-1`: switchable once-per-second network/correction summary, in the
        // frame loop only (never from the 64 Hz tick, D-40) and off by default.
        if net_summary_enabled
            && app_state.is_game()
            && (net_host.is_some() || net_client.is_some())
            && net_summary_clock.elapsed() >= Duration::from_secs(1)
        {
            net_summary_clock = Instant::now();
            log_network_summary(net_host.as_ref(), net_client.as_ref());
        }

        let submit_start = Instant::now();
        match app_state {
            state::AppState::Menu => {
                // `12a`: the menu only draws the light scene with its orbital
                // camera — no game map, no HUD and no simulation. `12b`: the
                // side panel (or the open settings screen) sits on top of it.
                let camera = menu.camera();
                renderer.draw_frame(&camera, 0.0);
                if settings_screen.is_open() {
                    settings_screen.draw(&mut renderer, &settings);
                } else if multiplayer.is_open() {
                    let _ = multiplayer.draw(&mut renderer);
                } else {
                    let _ = main_menu.draw(&mut renderer);
                }
            }
            state::AppState::Game => {
                if let Some(simulation) = game.as_ref() {
                    let current_eye = net_host.as_ref().map_or_else(
                        || {
                            net_client.as_ref().map_or_else(
                                || simulation.eye(),
                                |client| eye_of(client.local_player()),
                            )
                        },
                        |host| host.local_player().map_or(previous_eye, eye_of),
                    );
                    // The world advances in whole ticks of 15.625 ms but a frame
                    // lands anywhere between two of them, so the camera is drawn
                    // that fraction of the way from the previous tick to the
                    // current one. Without it the picture moves in 64 Hz steps
                    // and judders on any other refresh rate.
                    let eye = interpolate(previous_eye, current_eye, clock.alpha());
                    let camera =
                        Camera::new(eye, look.yaw, look.pitch).with_fov(f32::from(settings.fov));
                    view_model.set_fov(settings.weapon_fov);
                    renderer.draw_frame(&camera, clock.alpha());
                    if net_host.is_some() || net_client.is_some() {
                        let mut placeholders =
                            [RemotePlaceholder::default(); MAX_REMOTE_PLACEHOLDERS];
                        let mut count = 0_usize;
                        if let Some(host) = net_host.as_ref() {
                            for slot in 1_u8..10 {
                                if count >= MAX_REMOTE_PLACEHOLDERS {
                                    break;
                                }
                                if let Some(snapshot) = host.remote_snapshot(slot) {
                                    placeholders[count] = RemotePlaceholder {
                                        slot,
                                        pos: snapshot.pos,
                                        yaw: snapshot.yaw,
                                        pitch: snapshot.pitch,
                                        alive: snapshot.alive,
                                        unstable: host.remote_unstable(slot),
                                    };
                                    count += 1;
                                }
                            }
                        } else if let Some(client) = net_client.as_ref() {
                            for slot in 0_u8..10 {
                                if count >= MAX_REMOTE_PLACEHOLDERS {
                                    break;
                                }
                                if client.slot() == Some(slot) {
                                    continue;
                                }
                                if let Some(snapshot) = client.remote_snapshot(slot) {
                                    placeholders[count] = RemotePlaceholder {
                                        slot,
                                        pos: snapshot.pos,
                                        yaw: snapshot.yaw,
                                        pitch: snapshot.pitch,
                                        alive: snapshot.alive,
                                        unstable: client.remote_unstable(slot),
                                    };
                                    count += 1;
                                }
                            }
                        }
                        let _ = remote_layer.draw(&mut renderer, &camera, &placeholders[..count]);
                    } else if let Some(target) = dummy.as_ref() {
                        let placeholder = RemotePlaceholder {
                            slot: 1,
                            pos: target.feet,
                            yaw: 0,
                            pitch: 0,
                            alive: target.health.is_alive(),
                            unstable: false,
                        };
                        let _ = remote_layer.draw(&mut renderer, &camera, &[placeholder]);
                    }
                    if hud_state.hp > 0 {
                        view_model.draw(&mut renderer);
                    }
                    hud.draw(&mut renderer, &hud_state);
                    settings_screen.draw(&mut renderer, &settings);
                    debug_panel::draw(&mut renderer, &telemetry);
                }
            }
        }
        last_submit_ms = submit_start.elapsed().as_secs_f32() * 1_000.0;
        // Only while the panel or the log is on: wait for the GPU to finish the
        // frame so its real cost can be read. It costs nothing visible on a
        // scene this small and nothing at all while telemetry is off.
        if telemetry.wants_gpu_probe() {
            gl::finish();
            last_render_ms = submit_start.elapsed().as_secs_f32() * 1_000.0;
        } else {
            last_render_ms = -1.0;
        }
        window.swap();
        if !first_frame_logged {
            first_frame_logged = true;
            log::info!(
                "first frame presented {:.0} ms after the start of run()",
                boot.elapsed().as_secs_f32() * 1_000.0
            );
        }
        if let Some(active) = pacer.as_mut() {
            pace(active, &window);
        }

        // Once per second: show the numbers in the title and check that the
        // vsync the driver reported is really holding the frame rate.
        if title_clock.elapsed() >= Duration::from_secs(1) {
            title_clock = Instant::now();
            if let Some(report) = stats.report() {
                if pacer.is_none()
                    && frame_number > FORCED_LIMITER_AFTER
                    && report.avg_ms < refresh_period_ms * UNHELD_FRACTION
                {
                    // Frames are much shorter than a refresh: no vsync holds
                    // them, whatever the driver said. Hold them here.
                    pacer = Some(FramePacer::new(refresh_hz, Instant::now()));
                    limiter_forced = true;
                }
                let mut title = StackText::<128>::new();
                let mode = if pacer.is_some() {
                    "limiter"
                } else {
                    match interval {
                        SwapInterval::VSync => "vsync",
                        SwapInterval::LateSwapTearing => "adaptive vsync",
                        SwapInterval::Immediate => "no vsync",
                    }
                };
                let _ = write!(
                    title,
                    "OpenStrike | {:.0} fps | avg {:.1} ms | 99% {:.1} ms | max {:.1} ms | {mode}",
                    report.fps, report.avg_ms, report.p99_ms, report.max_ms
                );
                window.set_title(title.as_str());
            }
        }
    }

    // The run's numbers go to the log once, outside the loop (`D-40`).
    if let Some(summary) = stats.summary() {
        log::info!(
            "frame summary: {} frames, avg {:.2} ms ({:.0} fps), worst {:.1} ms, \
             {} over 20 ms, {} over 33 ms{}",
            summary.frames,
            summary.avg_ms,
            1_000.0 / summary.avg_ms.max(f32::EPSILON),
            summary.worst_ms,
            summary.hitches,
            summary.stalls,
            if limiter_forced {
                " (the driver ignored the vsync; the limiter was forced)"
            } else {
                ""
            }
        );
    }

    // The shutdown order is the declaration order reversed, which is the one
    // `main.c` spelled out: audio, then the renderer with its textures, then
    // the context and the window.
    save_settings(&settings);
    log::info!("OpenStrike closed cleanly");
    Ok(())
}

/// Milliseconds spent in each phase of the start-up, for the log and the CSV.
#[derive(Debug, Default)]
struct StartupPhases {
    entries: Vec<(&'static str, f32)>,
}

impl StartupPhases {
    /// Records how long the phase that just ended took and restarts `clock`.
    #[allow(clippy::disallowed_methods)] // about ten pushes at start-up, never per frame
    fn mark(&mut self, name: &'static str, clock: &mut Instant) {
        self.entries
            .push((name, clock.elapsed().as_secs_f32() * 1_000.0));
        *clock = Instant::now();
    }

    /// One `start-up <phase>: <ms>` line per phase, for the CSV header.
    fn lines(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|(name, ms)| format!("startup {name}: {ms:.0} ms"))
            .collect()
    }

    /// Writes the table to the log with the phase that dominated it.
    fn finish(&self, boot: Instant) {
        let total = boot.elapsed().as_secs_f32() * 1_000.0;
        let slowest = self
            .entries
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(("-", 0.0), |entry| *entry);
        for (name, ms) in &self.entries {
            log::info!("startup: {name:<30} {ms:>8.1} ms");
        }
        log::info!(
            "startup: total {total:.0} ms, slowest phase '{}' ({:.0} ms)",
            slowest.0,
            slowest.1
        );
    }
}

/// Sleeps until the pacer's deadline: short of it through the SDL timer, whose
/// resolution is coarse on Windows, and the last two milliseconds spinning.
fn pace(pacer: &mut FramePacer, window: &Window) {
    const SPIN: Duration = Duration::from_millis(2);
    loop {
        let remaining = pacer.remaining(Instant::now());
        if remaining.is_zero() {
            break;
        }
        if remaining > SPIN + Duration::from_millis(1) {
            let sleep = u32::try_from(remaining.saturating_sub(SPIN).as_millis()).unwrap_or(1);
            window.delay_ms(sleep.max(1));
        } else {
            std::hint::spin_loop();
        }
    }
    pacer.advance(Instant::now());
}

/// Point `alpha` of the way from `from` to `to`; `alpha` is clamped to `0..=1`.
///
/// It is the render interpolation of the camera: a presentation detail of the
/// game loop, outside the deterministic simulation.
#[must_use]
fn interpolate(from: Vec3, to: Vec3, alpha: f32) -> Vec3 {
    let alpha = if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        1.0
    };
    from.add(to.sub(from).scale(alpha))
}

/// The dummy of the offline match, standing on the floor at the first T spawn.
fn practice_target(simulation: &Simulation) -> PracticeTarget {
    let spawn = match_loop::default_client_spawn(&simulation.map);
    let mut body = PhysPlayer::at(spawn);
    body.on_ground = true;
    body.resolve_penetration(&simulation.broadphase);
    PracticeTarget::new(body.pos)
}

/// The weapons the local player owns until the economy of `10b` gives them.
///
/// TUNING placeholder of the demo loop, not a value of `06`: the AK-47 is the
/// weapon the HUD placeholder of `7b` already showed, the Glock-18 is the $0
/// pistol of the `VERIFIED` table and the knife is always carried. The grenade
/// slot stays empty (no `WeaponId` is a grenade, `9a`) and so does the C4
/// (`10c`). `10b` replaces this loadout with the real buy list; no value of
/// `06_REFERENCIA_GAME.md` changes.
fn starting_loadout() -> Inventory {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    let _ = inventory.equip(Slot::Knife, WeaponId::Knife);
    inventory
}

/// Saves the settings to `config/settings.cfg`; a failure only logs a warning
/// (`D-39` spirit: a missing folder or a read-only disk never aborts).
fn save_settings(settings: &Settings) {
    if let Err(error) = Settings::save(std::path::Path::new(SETTINGS_PATH), settings) {
        log::warn!("settings cannot be saved: {error}");
    }
}

/// Applies the master and effects volumes to the mixer channels.
///
/// No master bus exists in `SDL2_mixer` and there is no music channel yet, so
/// the two values combine into the gain of every effects channel (0..=128).
fn apply_audio_volume(audio: &Audio, settings: &Settings) {
    if !audio.is_enabled() {
        return;
    }
    let combined = i32::from(settings.master_volume) * i32::from(settings.effects_volume) / 100;
    let gain = (combined * 128 / 100).clamp(0, 128);
    let _ = sdl2::mixer::Channel::all().set_volume(gain);
}

/// Window dimension from an SDL event: never zero or negative.
fn screen_dimension(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0).max(1)
}

/// Handles one key press of the main menu (`12b`): arrows/WASD move the focus
/// and Enter/Space activate the focused button. Auto-repeat is ignored so one
/// press is one step and one activation.
fn handle_menu_key(
    main_menu: &mut menu::MainMenu,
    key: Keycode,
    repeat: bool,
) -> Option<menu::MenuAction> {
    if repeat {
        return None;
    }
    match key {
        Keycode::Up | Keycode::W | Keycode::Left | Keycode::A => {
            main_menu.move_focus(-1);
            None
        }
        Keycode::Down | Keycode::S | Keycode::Right | Keycode::D => {
            main_menu.move_focus(1);
            None
        }
        Keycode::Return | Keycode::Space => main_menu.activate(),
        _ => None,
    }
}

/// Handles one key press of the multiplayer screen (`12c`).
///
/// Tab and Up/Down move the focus, Enter runs the focused button or moves to
/// the next field, Backspace deletes, and letters, digits, `.` and `-` type
/// into the focused field. Auto-repeat is ignored so one press is one step.
fn handle_multiplayer_key(
    screen: &mut multiplayer_screen::MultiplayerScreen,
    key: Keycode,
    repeat: bool,
) {
    if repeat {
        return;
    }
    match key {
        Keycode::Tab | Keycode::Down => screen.focus_next(),
        Keycode::Up => screen.focus_prev(),
        Keycode::Return | Keycode::KpEnter => screen.activate(),
        Keycode::Backspace => screen.backspace(),
        _ => {
            if let Some(ch) = screen_text_char(key) {
                screen.push_char(ch);
            }
        }
    }
}

/// Printable character of a key for the text fields of the multiplayer screen.
fn screen_text_char(key: Keycode) -> Option<char> {
    match key {
        Keycode::Period => return Some('.'),
        Keycode::Minus => return Some('-'),
        _ => {}
    }
    let name = key_name(key)?;
    let mut chars = name.chars();
    let ch = chars.next()?;
    if chars.next().is_some() || !ch.is_ascii_alphanumeric() {
        return None;
    }
    Some(ch)
}

/// Logs the host endpoint once per session, so the log never repeats it and
/// never contains the token.
fn log_host_endpoint_once(ip: &str, port: u16) {
    use std::sync::atomic::{AtomicU16, Ordering};
    static LOGGED_PORT: AtomicU16 = AtomicU16::new(0);
    if LOGGED_PORT.swap(port, Ordering::Relaxed) == port {
        return;
    }
    log::info!("multiplayer: hosting on {ip}:{port}");
}

/// Handles one key press while the settings screen is open.
fn handle_settings_key(
    screen: &mut settings_screen::SettingsScreen,
    settings: &mut Settings,
    audio: &Audio,
    key: Keycode,
    repeat: bool,
) {
    if screen.rebinding().is_some() {
        if let Some(bound) = bound_key(key) {
            screen.capture_key(bound, settings);
            apply_audio_volume(audio, settings);
        }
        return;
    }
    // Auto-repeat would race through the menu; one press is one step.
    if repeat {
        return;
    }
    match key {
        Keycode::Tab | Keycode::E => screen.cycle_tab(true),
        Keycode::Q => screen.cycle_tab(false),
        Keycode::Up => screen.move_selection(-1),
        Keycode::Down => screen.move_selection(1),
        Keycode::Left => {
            screen.adjust(settings, -1);
            apply_audio_volume(audio, settings);
        }
        Keycode::Right => {
            screen.adjust(settings, 1);
            apply_audio_volume(audio, settings);
        }
        Keycode::Return => {
            if screen.tab() == settings_screen::SettingsTab::Keys {
                screen.begin_rebind();
            } else {
                screen.adjust(settings, 1);
                apply_audio_volume(audio, settings);
            }
        }
        _ => {}
    }
}

/// Canonical key name of an SDL key, from the table of `settings::KEY_NAMES`.
///
/// The same string is produced on Windows and Linux, so a binding saved on one
/// system works on the other (`11` §12).
fn key_name(key: Keycode) -> Option<&'static str> {
    Some(match key {
        Keycode::A => "A",
        Keycode::B => "B",
        Keycode::C => "C",
        Keycode::D => "D",
        Keycode::E => "E",
        Keycode::F => "F",
        Keycode::G => "G",
        Keycode::H => "H",
        Keycode::I => "I",
        Keycode::J => "J",
        Keycode::K => "K",
        Keycode::L => "L",
        Keycode::M => "M",
        Keycode::N => "N",
        Keycode::O => "O",
        Keycode::P => "P",
        Keycode::Q => "Q",
        Keycode::R => "R",
        Keycode::S => "S",
        Keycode::T => "T",
        Keycode::U => "U",
        Keycode::V => "V",
        Keycode::W => "W",
        Keycode::X => "X",
        Keycode::Y => "Y",
        Keycode::Z => "Z",
        Keycode::Num0 => "0",
        Keycode::Num1 => "1",
        Keycode::Num2 => "2",
        Keycode::Num3 => "3",
        Keycode::Num4 => "4",
        Keycode::Num5 => "5",
        Keycode::Num6 => "6",
        Keycode::Num7 => "7",
        Keycode::Num8 => "8",
        Keycode::Num9 => "9",
        Keycode::Space => "Space",
        Keycode::LCtrl => "LCtrl",
        Keycode::LShift => "LShift",
        Keycode::LAlt => "LAlt",
        Keycode::Tab => "Tab",
        Keycode::Return => "Enter",
        Keycode::Escape => "Escape",
        Keycode::Up => "Up",
        Keycode::Down => "Down",
        Keycode::Left => "Left",
        Keycode::Right => "Right",
        Keycode::F1 => "F1",
        Keycode::F2 => "F2",
        Keycode::F3 => "F3",
        _ => return None,
    })
}

/// Bound key of an SDL key, or `None` when the key is not in the table.
fn bound_key(key: Keycode) -> Option<BoundKey> {
    key_name(key).and_then(BoundKey::parse)
}

/// Loads a map and its collision into a playable simulation.
///
/// `12a`: the offline match calls this only on the transition from the menu to
/// `Game`, so the menu never pays for the complete game map.
fn load_simulation(path: &str) -> Result<Simulation, Box<dyn std::error::Error>> {
    let map = Map::load(path)?;
    let broadphase = Broadphase::build(&map);
    let spawn = map.spawn_ct(0);
    Ok(Simulation::new(map, broadphase, spawn))
}

/// Milliseconds since `start`, saturating at `u64::MAX`.
fn elapsed_ms(start: &Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Eye position of a player: feet plus `view_height`.
fn eye_of(player: PhysPlayer) -> Vec3 {
    Vec3::new(
        player.pos.x,
        player.pos.y + player.view_height(),
        player.pos.z,
    )
}

/// Horizontal speed of a player in units per second, for the HUD crosshair.
fn horizontal_speed(player: &PhysPlayer) -> f32 {
    let velocity = player.vel;
    Vec3::new(velocity.x, 0.0, velocity.z).length()
}

/// Captures the local input sample of one 64 Hz tick.
fn local_input_sample(input: &InputState, look: Look, reload: bool) -> LocalInput {
    let wish = look.wish(input);
    let mut flags = 0_u8;
    if input.jump_held {
        flags |= INPUT_FLAG_JUMP;
    }
    if input.crouch {
        flags |= INPUT_FLAG_CROUCH;
    }
    if input.walk {
        flags |= INPUT_FLAG_WALK;
    }
    if input.fire_held {
        flags |= INPUT_FLAG_FIRE;
    }
    if reload {
        flags |= INPUT_FLAG_RELOAD;
    }
    LocalInput {
        wish_x: wish.x,
        wish_z: wish.z,
        yaw_degrees: look.yaw,
        pitch_degrees: look.pitch,
        flags,
    }
}

/// Loaded match world plus the optional host or client runtime.
type StartedMatch = (Simulation, Option<HostMatch>, Option<ClientMatch>);

/// Hands the accepted menu session to the match loop and loads its map.
// The hand-off runs once per match; the large match states live in the caller
// for the whole match and are never created in the frame or tick path.
#[allow(clippy::large_stack_frames)]
fn start_network_match(
    handoff: multiplayer_screen::MatchHandoff,
    renderer: &mut Renderer,
) -> Result<StartedMatch, Box<dyn std::error::Error>> {
    let map_path = match &handoff {
        multiplayer_screen::MatchHandoff::Host { map, .. }
        | multiplayer_screen::MatchHandoff::Client { map, .. } => map.as_str(),
    };
    let simulation = load_simulation(map_path)?;
    renderer.load_map(&simulation.map)?;
    match handoff {
        multiplayer_screen::MatchHandoff::Host {
            host, player_name, ..
        } => {
            let host = HostMatch::from_host(host, &simulation.map, player_name.as_str())?;
            Ok((simulation, Some(host), None))
        }
        multiplayer_screen::MatchHandoff::Client { client, slot, .. } => {
            log::info!("match: client accepted in slot {slot}");
            let spawn = match_loop::default_client_spawn(&simulation.map);
            let client = ClientMatch::from_session(client, spawn);
            Ok((simulation, None, Some(client)))
        }
    }
}

/// Emits one token-free network/correction summary line from the frame loop.
fn log_network_summary(host: Option<&HostMatch>, client: Option<&ClientMatch>) {
    let mut line = StackText::<320>::new();
    if let Some(host) = host {
        let stats = host.stats();
        let mut input_drops = 0_u32;
        let mut starved = 0_u32;
        let mut accepted = 0_u32;
        let mut rejected = 0_u32;
        let mut unstable = 0_u32;
        for slot in 1_u8..10 {
            if let Some(counters) = host.input_counters(slot) {
                input_drops = input_drops
                    .saturating_add(counters.malformed)
                    .saturating_add(counters.invalid)
                    .saturating_add(counters.duplicate)
                    .saturating_add(counters.late)
                    .saturating_add(counters.far_ahead)
                    .saturating_add(counters.rate_limited)
                    .saturating_add(counters.queue_full);
                starved = starved.saturating_add(counters.starved);
            }
            if let Some(counters) = host.validation_counters(slot) {
                accepted = accepted.saturating_add(counters.accepted);
                rejected = rejected.saturating_add(counters.rejected);
            }
            if host.remote_unstable(slot) {
                unstable = unstable.saturating_add(1);
            }
        }
        let _ = write!(
            line,
            "net host tick={} players={} sent={} {}B/s recv={} {}B/s drop={}/{} hs_drop={} in_drop={} starved={} accept={} reject={} reasons={} unstable={}",
            host.host_tick(),
            host.player_count(),
            stats.packets_sent,
            stats.bytes_per_second_sent,
            stats.packets_received,
            stats.bytes_per_second_received,
            stats.discarded_size,
            stats.discarded_type,
            host.host_session().counters().discarded,
            input_drops,
            starved,
            accepted,
            rejected,
            host.reason_log().len(),
            unstable
        );
    } else if let Some(client) = client {
        let stats = client.stats();
        let reconcile = client.reconcile_counters();
        let events = client.event_counters().unwrap_or_default();
        let mut unstable = 0_u32;
        for slot in 0_u8..10 {
            if client.slot() != Some(slot) && client.remote_unstable(slot) {
                unstable = unstable.saturating_add(1);
            }
        }
        let _ = write!(
            line,
            "net client tick={} slot={:?} sent={} {}B/s recv={} {}B/s drop={}/{} snaps={} disc={} corr={} snaps_n={} mean={:.2} max={:.2} echo={} remote={} ev_acc={} ev_drop={} unstable={}",
            client.local_tick(),
            client.slot(),
            stats.packets_sent,
            stats.bytes_per_second_sent,
            stats.packets_received,
            stats.bytes_per_second_received,
            stats.discarded_size,
            stats.discarded_type,
            client.snapshots_received(),
            client.snapshots_discarded(),
            reconcile.corrections,
            reconcile.snaps,
            reconcile.mean_error,
            reconcile.max_error,
            client.events_received(),
            client.remote_events_received(),
            events.accepted,
            client.events_discarded() + events.malformed + events.wrong_length,
            unstable
        );
    }
    if !line.as_str().is_empty() {
        log::info!("{}", line.as_str());
    }
}

/// The player plus the world it moves in: what a tick and a frame need.
struct Simulation {
    map: Box<Map>,
    broadphase: Broadphase,
    player: PhysPlayer,
}

impl Simulation {
    /// Spawns the player at `spawn`, pushed out of any geometry (`F-32`).
    fn new(map: Box<Map>, broadphase: Broadphase, spawn: Vec3) -> Self {
        let mut player = PhysPlayer::at(spawn);
        // `main.c` starts the player on the ground; the penetration probe then
        // replaces that guess with the real floor.
        player.on_ground = true;
        let mut simulation = Self {
            map,
            broadphase,
            player,
        };
        simulation
            .player
            .resolve_penetration(&simulation.broadphase);
        simulation
    }

    /// One physics tick, then the jump edge is consumed.
    fn tick(&mut self, input: &mut InputState, look: Look) {
        let physics = PhysInput {
            wish_dir: look.wish(input),
            jump: input.jump_edge,
            jump_held: input.jump_held,
            crouch: input.crouch,
            walk: input.walk,
        };
        self.player
            .tick(&physics, &self.map, &self.broadphase, TICK_DT);
        // The edge belongs to one tick: the second tick of the same frame sees
        // `jump_edge == false`, so holding SPACE never auto-jumps.
        input.clear_jump_edge();
    }

    /// Horizontal speed of the player in units per second, for the crosshair
    /// of the HUD (`7b`).
    fn horizontal_speed(&self) -> f32 {
        let velocity = self.player.vel;
        // The length of the XZ part of the velocity, through the deterministic
        // vector maths of the core crate.
        Vec3::new(velocity.x, 0.0, velocity.z).length()
    }

    /// Eye position of the first-person camera: feet plus `view_height`.
    fn eye(&self) -> Vec3 {
        Vec3::new(
            self.player.pos.x,
            self.player.pos.y + self.player.view_height(),
            self.player.pos.z,
        )
    }
}

/// Movement keys of the current frame, the pending mouse delta and the edge.
// The flags mirror the C `InputState` one to one; an enum per key would only
// rename them and slow the per-frame path down.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default)]
struct InputState {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    crouch: bool,
    walk: bool,
    jump_held: bool,
    jump_edge: bool,
    fire_held: bool,
    reload_edge: bool,
    mouse_dx: f32,
    mouse_dy: f32,
    /// Slot keys 1–5 pressed since the last tick, in key order (`8d`).
    slot_requests: [bool; Slot::COUNT],
    /// Mouse wheel notches of this frame; positive is up (`8d`).
    wheel: i32,
}

impl InputState {
    /// Applies one key event through the key bindings of `settings`; SPACE
    /// raises the edge only on the press.
    fn set_key(&mut self, key: Keycode, pressed: bool, bindings: &[BoundKey; Action::COUNT]) {
        let Some(name) = key_name(key) else {
            return;
        };
        for action in Action::ALL {
            if bindings[action.index()].as_str() != name {
                continue;
            }
            match action {
                Action::Forward => self.forward = pressed,
                Action::Back => self.back = pressed,
                Action::Left => self.left = pressed,
                Action::Right => self.right = pressed,
                Action::Crouch => self.crouch = pressed,
                Action::Walk => self.walk = pressed,
                Action::Jump => self.set_jump(pressed),
                Action::SlotPrimary => self.request_slot(Slot::Primary, pressed),
                Action::SlotSecondary => self.request_slot(Slot::Secondary, pressed),
                Action::SlotKnife => self.request_slot(Slot::Knife, pressed),
                Action::SlotGrenades => self.request_slot(Slot::Grenades, pressed),
                Action::SlotC4 => self.request_slot(Slot::C4, pressed),
            }
        }
    }

    /// Key 1–5: the press asks for that slot of the inventory (`8d`).
    fn request_slot(&mut self, slot: Slot, pressed: bool) {
        if pressed {
            self.slot_requests[slot.index()] = true;
        }
    }

    /// Takes the slot the keys asked for this tick and clears the request, so
    /// one press asks for one switch.
    fn take_slot_request(&mut self) -> Option<Slot> {
        let mut requested = None;
        for (index, pressed) in self.slot_requests.iter_mut().enumerate() {
            if *pressed {
                *pressed = false;
                if requested.is_none() {
                    requested = Slot::from_index(index);
                }
            }
        }
        requested
    }

    /// Adds one mouse wheel event to the notches of the next tick.
    fn add_wheel(&mut self, notches: i32) {
        self.wheel = self.wheel.saturating_add(notches);
    }

    /// Takes the wheel notches of this tick: negative is down, positive is up.
    fn take_wheel(&mut self) -> i32 {
        let notches = self.wheel;
        self.wheel = 0;
        notches
    }

    /// SPACE: `pressed && !jump_held` is the rising edge of `main.c`.
    fn set_jump(&mut self, pressed: bool) {
        if pressed && !self.jump_held {
            self.jump_edge = true;
        }
        self.jump_held = pressed;
    }

    /// Adds one mouse motion event to the delta of the next tick.
    // Pixel deltas are far below 2^24, so the f32 conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    fn add_mouse(&mut self, dx: i32, dy: i32) {
        self.mouse_dx += dx as f32;
        self.mouse_dy += dy as f32;
    }

    /// Forgets every key, e.g. when the window loses the focus mid-press.
    fn release_all(&mut self) {
        *self = Self::default();
    }

    /// Clears the jump edge once its tick has consumed it.
    fn clear_jump_edge(&mut self) {
        self.jump_edge = false;
    }

    /// Raises the reload edge on the R key press.
    fn request_reload(&mut self) {
        self.reload_edge = true;
    }

    /// Takes the reload edge of this tick and clears it.
    fn take_reload_edge(&mut self) -> bool {
        let edge = self.reload_edge;
        self.reload_edge = false;
        edge
    }
}

/// Yaw and pitch of the view in degrees (`Camera` of `main.c`).
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    yaw: f32,
    pitch: f32,
}

impl Look {
    /// Folds the mouse delta of this tick into yaw and pitch (`update`), with
    /// the sensitivity and the vertical inversion of `11`.
    // The C `update` multiplies and then adds; `mul_add` is an FMA and rounds
    // differently, so the port keeps the two operations separate.
    #[allow(clippy::suboptimal_flops)]
    fn apply_mouse(&mut self, input: &mut InputState, settings: &Settings) {
        let invert = if settings.invert_y { -1.0 } else { 1.0 };
        let sensitivity = settings.sensitivity;
        self.yaw += input.mouse_dx * sensitivity;
        self.pitch -= input.mouse_dy * sensitivity * invert;
        self.pitch = self.pitch.clamp(-PITCH_MAX, PITCH_MAX);
        input.mouse_dx = 0.0;
        input.mouse_dy = 0.0;
    }

    /// Desired direction on the XZ plane, normalised; yaw 0 looks at `-Z`.
    #[must_use]
    fn wish(self, input: &InputState) -> Vec3 {
        let forward = Vec3::new(sin_deg(self.yaw), 0.0, -cos_deg(self.yaw));
        let right = Vec3::new(cos_deg(self.yaw), 0.0, sin_deg(self.yaw));
        let mut wish = Vec3::ZERO;
        if input.forward {
            wish = wish.add(forward);
        }
        if input.back {
            wish = wish.sub(forward);
        }
        if input.right {
            wish = wish.add(right);
        }
        if input.left {
            wish = wish.sub(right);
        }
        if wish.length() > MIN_WISH_LENGTH {
            wish.normalize()
        } else {
            Vec3::ZERO
        }
    }
}

/// Frame clock: wall time in, whole ticks out (`SDL_GetTicks64` of `main.c`).
struct Clock {
    last: Instant,
    frame_ms: f64,
    accumulator: Accumulator,
}

impl Clock {
    /// Starts the clock with an empty accumulator.
    fn new() -> Self {
        Self {
            last: Instant::now(),
            frame_ms: 0.0,
            accumulator: Accumulator::default(),
        }
    }

    /// Milliseconds since the previous call, advanced into whole ticks.
    fn advance(&mut self) -> u32 {
        let now = Instant::now();
        let frame_ms = now.duration_since(self.last).as_secs_f64() * 1000.0;
        self.last = now;
        self.frame_ms = frame_ms;
        self.accumulator.advance(frame_ms)
    }

    /// Wall time of the last frame in milliseconds, as the clock measured it.
    // A frame time is a few milliseconds; the f32 is plenty for a report.
    #[allow(clippy::cast_possible_truncation)]
    fn frame_ms(&self) -> f32 {
        self.frame_ms as f32
    }

    /// Fraction of a tick left over: the camera interpolates by it, and the
    /// renderer receives it for the remote players of `14b-1`.
    fn alpha(&self) -> f32 {
        self.accumulator.alpha()
    }
}

/// The fixed-step accumulator of `main.c`.
#[derive(Debug, Default)]
struct Accumulator {
    milliseconds: f64,
}

impl Accumulator {
    /// Adds `frame_ms` (clamped) and returns the ticks that are due.
    // Subtracting the exact 15.625 repeatedly is what `main.c` does, so the
    // float comparison of the loop condition is intentional.
    #[allow(clippy::while_float)]
    fn advance(&mut self, frame_ms: f64) -> u32 {
        let frame_ms = if frame_ms.is_finite() {
            frame_ms.clamp(0.0, MAX_FRAME_MS)
        } else {
            0.0
        };
        self.milliseconds += frame_ms;
        let mut ticks = 0;
        while self.milliseconds >= TICK_MS {
            self.milliseconds -= TICK_MS;
            ticks += 1;
        }
        ticks
    }

    /// Fraction of a tick left over, in `0.0..1.0`.
    // The fraction is a rendering hint of `0..1`; the width is irrelevant.
    #[allow(clippy::cast_possible_truncation)]
    fn alpha(&self) -> f32 {
        (self.milliseconds / TICK_MS) as f32
    }
}

/// Headless benchmark of the loop (`--bench`), the H-13 instrument of `M-9b`.
///
/// It times the same workload as `legacy-c/tests/bench.c`: 10,000 ticks and
/// 3,840 frames (60 s at 64 Hz) of the accumulator on the test room, with a
/// steady mouse delta so the yaw trigonometry runs on every tick. The renderer
/// is excluded on both sides (`D-48`): H-13 compares the CPU loop, and the GPU
/// frame pacing stays with `V-12`.
fn bench() -> Result<(), Box<dyn std::error::Error>> {
    /// Ticks of the tick phase, as in the C bench.
    const BENCH_TICKS: u32 = 10_000;
    /// Frames of the frame phase: 60 s at 64 Hz, as in the C bench.
    const BENCH_FRAMES: u32 = 60 * TICK_RATE;
    /// Ticks before the clock starts (page faults, first touch).
    const WARMUP_TICKS: u32 = 500;

    let mut simulation = load_simulation(TEST_ROOM)?;
    let settings = Settings::default();
    let mut input = InputState::default();
    input.set_key(Keycode::W, true, &settings.keys);
    let mut look = Look::default();

    println!(
        "bench: map '{}' (core {})",
        simulation.map.name.as_str(),
        openstrike_core::version()
    );

    for _ in 0..WARMUP_TICKS {
        input.add_mouse(1, 0);
        look.apply_mouse(&mut input, &settings);
        simulation.tick(&mut input, look);
    }

    let started = Instant::now();
    for _ in 0..BENCH_TICKS {
        input.add_mouse(1, 0);
        look.apply_mouse(&mut input, &settings);
        simulation.tick(&mut input, look);
    }
    let ticks_elapsed_ms = started.elapsed().as_secs_f64() * 1e3;
    let us_per_tick = ticks_elapsed_ms * 1e3 / f64::from(BENCH_TICKS);
    println!(
        "bench ticks: {BENCH_TICKS} ticks in {ticks_elapsed_ms:.3} ms \
         ({us_per_tick:.3} us/tick)"
    );

    let mut accumulator = Accumulator::default();
    let started = Instant::now();
    for _ in 0..BENCH_FRAMES {
        let ticks = accumulator.advance(TICK_MS);
        for _ in 0..ticks {
            input.add_mouse(1, 0);
            look.apply_mouse(&mut input, &settings);
            simulation.tick(&mut input, look);
        }
        // The camera of the frame, as the loop builds it before drawing.
        std::hint::black_box(Camera::new(simulation.eye(), look.yaw, look.pitch));
    }
    let frames_elapsed_ms = started.elapsed().as_secs_f64() * 1e3;
    let us_per_frame = frames_elapsed_ms * 1e3 / f64::from(BENCH_FRAMES);
    println!(
        "bench frames: {BENCH_FRAMES} frames in {frames_elapsed_ms:.3} ms \
         ({us_per_frame:.3} us/frame, {:.4} ms/frame)",
        us_per_frame / 1e3
    );

    let position = std::hint::black_box(simulation.player.pos);
    println!(
        "bench final: pos ({:.9}, {:.9}, {:.9}) yaw {:.9}",
        position.x, position.y, position.z, look.yaw
    );
    Ok(())
}

/// Headless self-test of the loop (`--selftest`, run by the CI Wine job).
///
/// It walks, jumps once, keeps SPACE held and reports the time per tick, which
/// is the instrument of hypothesis H-13. It never touches SDL, so it runs on a
/// machine without a display.
fn selftest() -> Result<(), Box<dyn std::error::Error>> {
    /// Tick at which SPACE is pressed.
    const JUMP_TICK: u32 = 64;
    /// Tick at which SPACE is released; holding it must not jump again.
    const RELEASE_TICK: u32 = 320;

    let mut simulation = load_simulation(TEST_ROOM)?;
    let settings = Settings::default();
    let mut input = InputState::default();
    input.set_key(Keycode::W, true, &settings.keys);
    let look = Look::default();

    let start = simulation.player.pos;
    let mut jumps = 0_u32;
    let mut was_on_ground = simulation.player.on_ground;
    let started = Instant::now();

    for tick in 0..SELFTEST_TICKS {
        if tick == JUMP_TICK {
            input.set_key(Keycode::Space, true, &settings.keys);
        }
        if tick == RELEASE_TICK {
            input.set_key(Keycode::Space, false, &settings.keys);
        }
        simulation.tick(&mut input, look);
        if was_on_ground && !simulation.player.on_ground && simulation.player.vel.y > 0.0 {
            jumps += 1;
        }
        was_on_ground = simulation.player.on_ground;
    }

    let elapsed = started.elapsed();
    let per_tick_us = elapsed.as_secs_f64() * 1e6 / f64::from(SELFTEST_TICKS);
    println!(
        "openstrike --selftest: {SELFTEST_TICKS} ticks at {TICK_RATE} Hz in {:.3} ms \
         ({per_tick_us:.3} us/tick), {jumps} jump(s), pos ({:.2}, {:.2}, {:.2})",
        elapsed.as_secs_f64() * 1000.0,
        simulation.player.pos.x,
        simulation.player.pos.y,
        simulation.player.pos.z
    );

    if jumps != 1 {
        return Err(format!("holding SPACE produced {jumps} jumps, expected 1").into());
    }
    if simulation.player.pos.sub(start).length() < 1.0 {
        return Err("the player did not move".into());
    }
    let position = simulation.player.pos;
    if !position.x.is_finite() || !position.y.is_finite() || !position.z.is_finite() {
        return Err("the player ended with a non-finite position".into());
    }
    println!("openstrike --selftest: ok");
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the accumulator maths is exact on these inputs

    use super::*;

    #[test]
    fn one_frame_of_15_625_ms_runs_exactly_one_tick() {
        let mut accumulator = Accumulator::default();
        assert_eq!(accumulator.advance(TICK_MS), 1);
        assert_eq!(accumulator.advance(TICK_MS), 1);
        assert!(accumulator.alpha() < 1.0, "the fraction stays below a tick");
    }

    #[test]
    fn a_31_25_ms_frame_runs_two_ticks() {
        let mut accumulator = Accumulator::default();
        assert_eq!(accumulator.advance(31.25), 2);
        assert_eq!(accumulator.advance(31.25), 2);
    }

    #[test]
    fn a_long_pause_is_clamped_to_250_ms() {
        let mut accumulator = Accumulator::default();
        // A breakpoint or a desktop switch must not explode the accumulator:
        // 250 ms are 16 ticks, never the 3,840 a 60 s pause would owe.
        assert_eq!(accumulator.advance(60_000.0), 16);
        assert!(accumulator.alpha() < 1.0, "the clamp leaves a small rest");
    }

    #[test]
    fn a_negative_or_nan_frame_time_runs_no_tick() {
        let mut accumulator = Accumulator::default();
        assert_eq!(accumulator.advance(-5.0), 0);
        assert_eq!(accumulator.advance(f64::NAN), 0);
        assert_eq!(accumulator.alpha(), 0.0);
    }

    #[test]
    fn space_raises_the_edge_only_on_the_press() {
        let bindings = Settings::default().keys;
        let mut input = InputState::default();
        input.set_key(Keycode::Space, true, &bindings);
        assert!(input.jump_edge, "the press is the edge");
        input.set_key(Keycode::Space, true, &bindings); // auto-repeat of a held key
        assert!(input.jump_edge);
        input.clear_jump_edge();
        input.set_key(Keycode::Space, true, &bindings); // still held: no new edge
        assert!(!input.jump_edge, "a held SPACE is not a new press");
        assert!(input.jump_held, "the key stays held for the jump cut");
        input.set_key(Keycode::Space, false, &bindings);
        assert!(!input.jump_held);
        input.set_key(Keycode::Space, true, &bindings);
        assert!(input.jump_edge, "a second press is a second edge");
    }

    #[test]
    fn a_rebound_key_drives_the_action_and_the_old_key_does_nothing() {
        let mut settings = Settings::default();
        settings.rebind(
            Action::Jump,
            BoundKey::parse("Up").expect("Up is a key name"),
        );
        let mut input = InputState::default();
        input.set_key(Keycode::Up, true, &settings.keys);
        assert!(input.jump_edge, "the new key jumps");
        input.clear_jump_edge();
        input.set_key(Keycode::Up, false, &settings.keys);
        assert!(!input.jump_held, "releasing the new key ends the hold");
        input.set_key(Keycode::Space, true, &settings.keys);
        assert!(!input.jump_edge, "the old key no longer jumps");
        assert!(!input.jump_held, "the old key no longer holds the jump");
    }

    #[test]
    fn the_camera_is_drawn_between_the_two_last_ticks() {
        let from = Vec3::new(0.0, 28.0, 0.0);
        let to = Vec3::new(10.0, 36.0, -4.0);
        assert_eq!(interpolate(from, to, 0.0), from);
        assert_eq!(interpolate(from, to, 1.0), to);
        let half = interpolate(from, to, 0.5);
        assert_eq!((half.x, half.y, half.z), (5.0, 32.0, -2.0));
    }

    #[test]
    fn a_bad_alpha_never_draws_outside_the_two_ticks() {
        let from = Vec3::new(0.0, 0.0, 0.0);
        let to = Vec3::new(8.0, 0.0, 0.0);
        assert_eq!(interpolate(from, to, -3.0), from);
        assert_eq!(interpolate(from, to, 7.0), to);
        assert_eq!(interpolate(from, to, f32::NAN), to);
    }

    #[test]
    fn a_frame_without_a_tick_still_turns_the_view() {
        // The loop applies the mouse once per frame, before the ticks: a frame
        // that runs no tick must not keep the delta waiting.
        let settings = Settings::default();
        let mut input = InputState::default();
        let mut look = Look::default();
        input.add_mouse(10, 0);
        look.apply_mouse(&mut input, &settings);
        assert!(look.yaw > 0.0);
        assert_eq!(input.mouse_dx, 0.0);
    }

    #[test]
    fn the_second_tick_of_a_frame_does_not_jump() {
        let bindings = Settings::default().keys;
        let mut input = InputState::default();
        input.set_key(Keycode::Space, true, &bindings);
        // Tick 1 of the frame: the physics sees the edge, then consumes it.
        assert!(input.jump_edge);
        input.clear_jump_edge();
        // Tick 2 of the same frame.
        assert!(!input.jump_edge, "the second tick must not jump again");
        assert!(input.jump_held, "the key is still held for the jump cut");
    }

    #[test]
    fn the_mouse_delta_turns_the_view_and_is_consumed() {
        let settings = Settings::default();
        let mut input = InputState::default();
        let mut look = Look::default();
        input.add_mouse(10, -20);
        look.apply_mouse(&mut input, &settings);
        let yaw_step = 10.0 * settings.sensitivity;
        let pitch_step = 20.0 * settings.sensitivity;
        assert!((look.yaw - yaw_step).abs() < 1e-6);
        assert!((look.pitch - pitch_step).abs() < 1e-6);
        assert_eq!(input.mouse_dx, 0.0);
        assert_eq!(input.mouse_dy, 0.0);
    }

    #[test]
    fn the_sensitivity_and_the_inversion_of_11_move_the_view() {
        let settings = Settings {
            sensitivity: 0.3,
            invert_y: true,
            ..Settings::default()
        };
        let mut input = InputState::default();
        let mut look = Look::default();
        input.add_mouse(10, -20);
        look.apply_mouse(&mut input, &settings);
        assert!((look.yaw - 3.0).abs() < 1e-6);
        assert!(
            (look.pitch + 6.0).abs() < 1e-6,
            "inverted Y moves the pitch the other way: {}",
            look.pitch
        );
    }

    #[test]
    fn the_pitch_stops_at_89_degrees() {
        let settings = Settings::default();
        let mut input = InputState::default();
        let mut look = Look::default();
        input.add_mouse(0, -100_000);
        look.apply_mouse(&mut input, &settings);
        assert_eq!(look.pitch, PITCH_MAX);
        input.add_mouse(0, 100_000);
        look.apply_mouse(&mut input, &settings);
        assert_eq!(look.pitch, -PITCH_MAX);
    }

    #[test]
    fn the_wish_direction_follows_the_yaw_convention() {
        let bindings = Settings::default().keys;
        let mut input = InputState::default();
        input.set_key(Keycode::W, true, &bindings);
        let wish = Look::default().wish(&input);
        assert!((wish.z + 1.0).abs() < 1e-6, "yaw 0 walks at -Z: {wish:?}");
        let turned = Look {
            yaw: 90.0,
            pitch: 0.0,
        };
        let wish = turned.wish(&input);
        assert!((wish.x - 1.0).abs() < 1e-6, "yaw 90 walks at +X: {wish:?}");
    }

    #[test]
    fn without_a_key_the_wish_is_zero() {
        let input = InputState::default();
        assert_eq!(Look::default().wish(&input), Vec3::ZERO);
    }

    #[test]
    fn losing_the_focus_releases_every_key() {
        let bindings = Settings::default().keys;
        let mut input = InputState::default();
        input.set_key(Keycode::W, true, &bindings);
        input.set_key(Keycode::Space, true, &bindings);
        input.add_mouse(5, 5);
        input.release_all();
        assert!(!input.forward);
        assert!(!input.jump_held);
        assert_eq!(input.mouse_dx, 0.0);
    }

    #[test]
    fn menu_keys_move_the_focus_and_activate_without_repeat() {
        let mut main_menu = menu::MainMenu::new();
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::Down, false), None);
        assert_eq!(main_menu.focus(), 1);
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::S, true), None);
        assert_eq!(main_menu.focus(), 1, "auto-repeat must not move the focus");
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Return, false),
            Some(menu::MenuAction::Multiplayer)
        );
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::Down, false), None);
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Return, false),
            Some(menu::MenuAction::Settings)
        );
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::Down, false), None);
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Space, false),
            Some(menu::MenuAction::Credits)
        );
        assert!(main_menu.credits_open());
        // The credits overlay ignores navigation and closes on activation.
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::Up, false), None);
        assert_eq!(main_menu.focus(), 3);
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Return, false),
            None
        );
        assert!(!main_menu.credits_open());
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::W, false), None);
        assert_eq!(main_menu.focus(), 2);
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::A, false), None);
        assert_eq!(main_menu.focus(), 1);
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::A, false), None);
        assert_eq!(main_menu.focus(), 0);
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Return, false),
            Some(menu::MenuAction::Play)
        );
        assert_eq!(handle_menu_key(&mut main_menu, Keycode::Up, false), None);
        assert_eq!(main_menu.focus(), 4);
        assert_eq!(
            handle_menu_key(&mut main_menu, Keycode::Return, false),
            Some(menu::MenuAction::Quit)
        );
    }

    #[test]
    fn multiplayer_keys_type_into_the_focused_field() {
        let mut screen = multiplayer_screen::MultiplayerScreen::new();
        screen.open("Player", 27015, "127.0.0.1", TEST_ROOM);
        handle_multiplayer_key(&mut screen, Keycode::Down, false);
        handle_multiplayer_key(&mut screen, Keycode::Return, false);
        assert_eq!(screen.page(), multiplayer_screen::Page::Join);
        // The address field is focused; `.` and digits reach it.
        handle_multiplayer_key(&mut screen, Keycode::Backspace, true);
        assert_eq!(screen_text_char(Keycode::Period), Some('.'));
        assert_eq!(screen_text_char(Keycode::Up), None);
        assert_eq!(screen_text_char(Keycode::Num5), Some('5'));
        handle_multiplayer_key(&mut screen, Keycode::Tab, false);
        assert_eq!(screen.focus(), 1);
    }
}
