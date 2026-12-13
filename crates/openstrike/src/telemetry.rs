// Copyright (c) 2026 OpenStrike Project
// telemetry.rs is part of OpenStrike.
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

//! Debug telemetry: what the machine and the game are doing, on screen (the
//! panel of `renderer::debug_panel`) and in a CSV log.
//!
//! ```text
//! frame loop ──push_frame()──► atomics ──┐
//!                                        ▼
//!   telemetry thread (every 0.5 s): CPU and RAM of the machine and of the game
//!                                        │ every second
//!                                        ▼
//!                       telemetry/telemetry_<unix time>.csv
//! ```
//!
//! **Off by default and free while off.** Nothing runs, no thread exists and
//! no file is created until the panel is opened for the first time (key `F3`)
//! or the game starts with `--telemetry`. From then on a thread wakes twice a
//! second; the frame loop only does a few atomic additions and writes into
//! fixed arrays, so it allocates nothing and does no file I/O (`D-40`).
//!
//! **GPU honesty.** OpenGL 2.1 has no timer query and no portable "GPU load".
//! The game therefore measures what it *can* see: the time from the first
//! draw call of the frame until `glFinish` returns (`render`), and the part of
//! it that the CPU spent issuing commands (`submit`). The difference is the
//! GPU tail. It is an estimate, labelled as such on screen and in the log.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::frame_stats::{FrameReport, FrameStats};
use crate::platform::gl::{self, VramInfo};
use crate::platform::sysinfo::{self, StaticInfo, SysSample, SysSampler};

/// Frame times kept for the frame graph (about 2.5 s at 60 fps).
pub const FRAME_HISTORY: usize = 150;

/// Samples kept for the CPU, GPU and RAM graphs (45 s at one sample per 0.5 s).
pub const SAMPLE_HISTORY: usize = 90;

/// Time between two measurements of the machine.
pub const SAMPLE_PERIOD: Duration = Duration::from_millis(500);

/// A measurement window becomes a CSV row after this many samples (1 s).
const SAMPLES_PER_ROW: u32 = 2;

/// Frames slower than this are a visible hitch (below 50 fps).
const HITCH_US: u64 = 20_000;

/// Frames slower than this are a stall (below 30 fps).
const STALL_US: u64 = 33_400;

/// How much of the panel is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelMode {
    /// Nothing is drawn.
    #[default]
    Off,
    /// One small block: fps, frame graph, CPU and RAM in one line.
    Compact,
    /// Every graph and every figure.
    Full,
}

impl PanelMode {
    /// The mode the `F3` key switches to: off → compact → full → off.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Compact,
            Self::Compact => Self::Full,
            Self::Full => Self::Off,
        }
    }
}

/// A fixed-capacity ring of `f32`, oldest value first when read.
#[derive(Clone, Debug)]
pub struct Ring<const N: usize> {
    values: [f32; N],
    len: usize,
    head: usize,
}

impl<const N: usize> Default for Ring<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Ring<N> {
    /// An empty ring.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            values: [0.0; N],
            len: 0,
            head: 0,
        }
    }

    /// Appends a value, dropping the oldest one when full. A non-finite value
    /// is stored as `0` so a bad reading never breaks a graph.
    pub fn push(&mut self, value: f32) {
        self.values[self.head] = if value.is_finite() { value } else { 0.0 };
        self.head = (self.head + 1) % N;
        self.len = (self.len + 1).min(N);
    }

    /// Values stored.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing was pushed yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The `index`-th value counting from the oldest one.
    #[must_use]
    pub const fn get(&self, index: usize) -> Option<f32> {
        if index >= self.len {
            return None;
        }
        let start = (self.head + N - self.len) % N;
        Some(self.values[(start + index) % N])
    }

    /// Most recent value.
    #[must_use]
    pub fn last(&self) -> Option<f32> {
        self.len.checked_sub(1).and_then(|index| self.get(index))
    }

    /// Largest value stored, `0` when empty.
    #[must_use]
    pub fn max(&self) -> f32 {
        (0..self.len)
            .filter_map(|index| self.get(index))
            .fold(0.0, f32::max)
    }
}

/// Which vendor extension answers the video memory question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VramKind {
    Nvidia,
    Amd,
    Unavailable,
}

/// What the frame loop reports after every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameSample {
    /// Wall time of the whole frame, events to events, in milliseconds.
    pub frame_ms: f32,
    /// Time the CPU spent issuing the frame's draw calls, in milliseconds.
    pub submit_ms: f32,
    /// Time until the GPU finished the frame (`glFinish`); negative when the
    /// loop did not measure it.
    pub render_ms: f32,
    /// Simulation ticks the frame ran.
    pub ticks: u32,
}

/// What [`Telemetry::new`] needs to know.
#[derive(Clone, Debug)]
pub struct TelemetryConfig {
    /// Folder the CSV files go to (created on demand).
    pub directory: PathBuf,
    /// Start the thread and the CSV at once, without opening the panel.
    pub autostart: bool,
    /// `GL_RENDERER` of the context, for the header and the panel.
    pub gpu_name: String,
    /// Free-form lines for the CSV header (version, display, swap mode, …).
    pub notes: Vec<String>,
    /// Ask the driver for video memory (needs a current GL context).
    pub probe_vram: bool,
}

/// Numbers shared between the frame loop and the telemetry thread.
#[derive(Debug, Default)]
struct Shared {
    stop: AtomicBool,
    frames: AtomicU64,
    wall_us: AtomicU64,
    submit_us: AtomicU64,
    render_us: AtomicU64,
    render_frames: AtomicU64,
    worst_us: AtomicU32,
    hitches: AtomicU32,
    stalls: AtomicU32,
    ticks: AtomicU64,
    vram_free_kb: AtomicU32,
    /// Sequence number of the newest sample and the sample itself.
    sample: Mutex<(u64, SysSample)>,
}

/// The telemetry of one run.
#[derive(Debug)]
pub struct Telemetry {
    mode: PanelMode,
    config: TelemetryConfig,
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    csv_path: Option<PathBuf>,
    info: StaticInfo,
    started: Instant,
    vram_kind: Option<VramKind>,
    vram: Option<VramInfo>,
    stats: FrameStats,
    report: Option<FrameReport>,
    frame_ring: Ring<FRAME_HISTORY>,
    cpu_game: Ring<SAMPLE_HISTORY>,
    cpu_sys: Ring<SAMPLE_HISTORY>,
    render_ring: Ring<SAMPLE_HISTORY>,
    ram_game_pct: Ring<SAMPLE_HISTORY>,
    ram_sys_pct: Ring<SAMPLE_HISTORY>,
    last: SysSample,
    last_seq: u64,
    last_refresh: Instant,
    // Accumulators since the last refresh, for the averages on screen.
    acc_render_ms: f64,
    acc_render_frames: u32,
    acc_submit_ms: f64,
    acc_frames: u32,
    acc_ticks: u32,
    render_ms: f32,
    submit_ms: f32,
    ticks_per_second: f32,
}

impl Telemetry {
    /// Telemetry that is off (or, with `autostart`, already recording).
    #[must_use]
    pub fn new(config: TelemetryConfig) -> Self {
        let now = Instant::now();
        let mut telemetry = Self {
            mode: PanelMode::Off,
            config,
            shared: new_shared(),
            worker: None,
            csv_path: None,
            info: StaticInfo::default(),
            started: now,
            vram_kind: None,
            vram: None,
            stats: FrameStats::new(),
            report: None,
            frame_ring: Ring::new(),
            cpu_game: Ring::new(),
            cpu_sys: Ring::new(),
            render_ring: Ring::new(),
            ram_game_pct: Ring::new(),
            ram_sys_pct: Ring::new(),
            last: SysSample::default(),
            last_seq: 0,
            last_refresh: now,
            acc_render_ms: 0.0,
            acc_render_frames: 0,
            acc_submit_ms: 0.0,
            acc_frames: 0,
            acc_ticks: 0,
            render_ms: -1.0,
            submit_ms: 0.0,
            ticks_per_second: 0.0,
        };
        if telemetry.config.autostart {
            telemetry.ensure_worker();
        }
        telemetry
    }

    /// Switches the panel (`F3`). The first call starts the thread and the CSV.
    pub fn cycle_mode(&mut self) {
        self.mode = self.mode.next();
        if self.mode != PanelMode::Off {
            self.ensure_worker();
        }
    }

    /// Mode of the panel.
    #[must_use]
    pub const fn mode(&self) -> PanelMode {
        self.mode
    }

    /// Whether the frame loop must report frames (panel open or recording).
    #[must_use]
    pub const fn active(&self) -> bool {
        self.worker.is_some()
    }

    /// Whether the loop should measure the GPU (`glFinish`) this frame.
    #[must_use]
    pub const fn wants_gpu_probe(&self) -> bool {
        self.worker.is_some()
    }

    /// Path of the CSV file, once recording started.
    #[must_use]
    pub fn csv_path(&self) -> Option<&Path> {
        self.csv_path.as_deref()
    }

    /// Facts about the machine (empty until the thread started).
    #[must_use]
    pub const fn machine(&self) -> &StaticInfo {
        &self.info
    }

    /// `GL_RENDERER` of the context.
    #[must_use]
    pub fn gpu_name(&self) -> &str {
        &self.config.gpu_name
    }

    /// Seconds since the telemetry was created.
    #[must_use]
    pub fn uptime_secs(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    fn ensure_worker(&mut self) {
        if self.worker.is_some() {
            return;
        }
        self.info = sysinfo::static_info();
        let (writer, path) = open_csv(&self.config, &self.info);
        self.csv_path = path;
        let shared = Arc::clone(&self.shared);
        let started = self.started;
        let spawned = std::thread::Builder::new()
            .name(String::from("telemetry"))
            .spawn(move || worker_loop(&shared, writer, started));
        match spawned {
            Ok(handle) => {
                self.worker = Some(handle);
                self.last_refresh = Instant::now();
                log::info!(
                    "telemetry on: {}",
                    self.csv_path.as_ref().map_or_else(
                        || String::from("no CSV file (the folder is not writable)"),
                        |path| path.display().to_string()
                    )
                );
            }
            Err(error) => {
                log::warn!("telemetry thread could not start: {error}");
                self.mode = PanelMode::Off;
            }
        }
    }

    /// Records one frame. Cheap: a few atomic additions and array writes.
    pub fn push_frame(&mut self, frame: FrameSample) {
        if self.worker.is_none() || !frame.frame_ms.is_finite() || frame.frame_ms < 0.0 {
            return;
        }
        self.stats.record(frame.frame_ms);
        self.frame_ring.push(frame.frame_ms);

        let shared = &*self.shared;
        let wall_us = to_us(frame.frame_ms);
        shared.frames.fetch_add(1, Ordering::Relaxed);
        shared.wall_us.fetch_add(wall_us, Ordering::Relaxed);
        shared
            .submit_us
            .fetch_add(to_us(frame.submit_ms), Ordering::Relaxed);
        shared.worst_us.fetch_max(
            u32::try_from(wall_us).unwrap_or(u32::MAX),
            Ordering::Relaxed,
        );
        if wall_us > HITCH_US {
            shared.hitches.fetch_add(1, Ordering::Relaxed);
        }
        if wall_us > STALL_US {
            shared.stalls.fetch_add(1, Ordering::Relaxed);
        }
        shared
            .ticks
            .fetch_add(u64::from(frame.ticks), Ordering::Relaxed);
        self.acc_frames += 1;
        self.acc_submit_ms += f64::from(frame.submit_ms);
        self.acc_ticks += frame.ticks;
        if frame.render_ms >= 0.0 && frame.render_ms.is_finite() {
            shared
                .render_us
                .fetch_add(to_us(frame.render_ms), Ordering::Relaxed);
            shared.render_frames.fetch_add(1, Ordering::Relaxed);
            self.acc_render_frames += 1;
            self.acc_render_ms += f64::from(frame.render_ms);
        }
    }

    /// Pulls the newest measurement of the machine into the graphs. Call it once
    /// per frame; it does real work twice a second.
    // Counters of one half second fit an `f32` exactly.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn refresh(&mut self) {
        if self.worker.is_none() || self.last_refresh.elapsed() < SAMPLE_PERIOD {
            return;
        }
        let window = self.last_refresh.elapsed().as_secs_f32().max(0.001);
        self.last_refresh = Instant::now();
        self.report = self.stats.report();

        if self.acc_render_frames > 0 {
            self.render_ms = (self.acc_render_ms / f64::from(self.acc_render_frames)) as f32;
        } else {
            self.render_ms = -1.0;
        }
        if self.acc_frames > 0 {
            self.submit_ms = (self.acc_submit_ms / f64::from(self.acc_frames)) as f32;
        }
        self.ticks_per_second = self.acc_ticks as f32 / window;
        self.render_ring.push(self.render_ms.max(0.0));
        self.acc_render_ms = 0.0;
        self.acc_render_frames = 0;
        self.acc_submit_ms = 0.0;
        self.acc_frames = 0;
        self.acc_ticks = 0;

        // A poisoned lock still holds the last complete sample.
        let newest = *self
            .shared
            .sample
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if newest.0 != self.last_seq {
            self.last_seq = newest.0;
            self.last = newest.1;
            self.cpu_game.push(self.last.proc_cpu);
            self.cpu_sys.push(self.last.sys_cpu);
            if self.last.sys_ram_total_mb > 0.0 {
                self.ram_game_pct
                    .push(self.last.proc_ram_mb / self.last.sys_ram_total_mb * 100.0);
                self.ram_sys_pct
                    .push(self.last.sys_ram_used_mb / self.last.sys_ram_total_mb * 100.0);
            }
        }
        self.refresh_vram();
    }

    fn refresh_vram(&mut self) {
        if !self.config.probe_vram {
            return;
        }
        let kind = *self.vram_kind.get_or_insert_with(|| {
            if gl::has_extension("GL_NVX_gpu_memory_info") {
                VramKind::Nvidia
            } else if gl::has_extension("GL_ATI_meminfo") {
                VramKind::Amd
            } else {
                VramKind::Unavailable
            }
        });
        let info = match kind {
            VramKind::Nvidia => gl::vram_info(true, false),
            VramKind::Amd => gl::vram_info(false, true),
            VramKind::Unavailable => None,
        };
        if let Some(info) = info {
            self.shared
                .vram_free_kb
                .store(info.free_kb, Ordering::Relaxed);
        }
        self.vram = info;
    }

    /// Frame-time report of the last window (`None` before the first refresh).
    #[must_use]
    pub const fn report(&self) -> Option<FrameReport> {
        self.report
    }

    /// Wall time of the last frames, oldest first.
    #[must_use]
    pub const fn frames(&self) -> &Ring<FRAME_HISTORY> {
        &self.frame_ring
    }

    /// CPU use of the game as a share of the whole machine, per sample.
    #[must_use]
    pub const fn cpu_game(&self) -> &Ring<SAMPLE_HISTORY> {
        &self.cpu_game
    }

    /// CPU use of the whole machine, per sample.
    #[must_use]
    pub const fn cpu_system(&self) -> &Ring<SAMPLE_HISTORY> {
        &self.cpu_sys
    }

    /// Frame render time (`glFinish`), average per sample.
    #[must_use]
    pub const fn render_history(&self) -> &Ring<SAMPLE_HISTORY> {
        &self.render_ring
    }

    /// RAM held by the game, as a percentage of the installed RAM.
    #[must_use]
    pub const fn ram_game_percent(&self) -> &Ring<SAMPLE_HISTORY> {
        &self.ram_game_pct
    }

    /// RAM in use on the machine, as a percentage of the installed RAM.
    #[must_use]
    pub const fn ram_system_percent(&self) -> &Ring<SAMPLE_HISTORY> {
        &self.ram_sys_pct
    }

    /// Newest measurement of the machine and of the game.
    #[must_use]
    pub const fn system(&self) -> SysSample {
        self.last
    }

    /// Average render time in the last window, `None` when not measured.
    #[must_use]
    pub fn render_ms(&self) -> Option<f32> {
        (self.render_ms >= 0.0).then_some(self.render_ms)
    }

    /// Average time the CPU spent issuing draw calls in the last window.
    #[must_use]
    pub const fn submit_ms(&self) -> f32 {
        self.submit_ms
    }

    /// Simulation ticks per second in the last window (64 when the loop keeps up).
    #[must_use]
    pub const fn ticks_per_second(&self) -> f32 {
        self.ticks_per_second
    }

    /// Video memory, when the driver tells.
    #[must_use]
    pub const fn vram(&self) -> Option<VramInfo> {
        self.vram
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            handle.thread().unpark();
            let _ = handle.join();
        }
    }
}

/// Milliseconds to whole microseconds; a bad value counts as zero.
/// The state shared with the telemetry thread; one allocation at start-up.
#[allow(clippy::disallowed_methods)]
fn new_shared() -> Arc<Shared> {
    Arc::new(Shared::default())
}

fn to_us(milliseconds: f32) -> u64 {
    if milliseconds.is_finite() && milliseconds > 0.0 {
        // Truncation to whole microseconds is intended.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let micros = (f64::from(milliseconds) * 1_000.0) as u64;
        micros
    } else {
        0
    }
}

/// Opens the CSV and writes its header. `None` writer when the folder is not
/// writable: the panel keeps working, only the file is missing.
fn open_csv(
    config: &TelemetryConfig,
    info: &StaticInfo,
) -> (Option<BufWriter<File>>, Option<PathBuf>) {
    if let Err(error) = std::fs::create_dir_all(&config.directory) {
        log::warn!(
            "telemetry folder '{}' cannot be created: {error}",
            config.directory.display()
        );
        return (None, None);
    }
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let path = config
        .directory
        .join(format!("telemetry_{}.csv", unix.as_secs()));
    let file = match File::create(&path) {
        Ok(file) => file,
        Err(error) => {
            log::warn!(
                "telemetry file '{}' cannot be created: {error}",
                path.display()
            );
            return (None, None);
        }
    };
    let mut writer = BufWriter::new(file);
    let mut header = String::new();
    let _ = writeln!(header, "# OpenStrike telemetry, one row per second");
    let _ = writeln!(header, "# started_unix_ms: {}", unix.as_millis());
    let _ = writeln!(header, "# os: {}", info.os);
    let _ = writeln!(header, "# cpu: {}", info.cpu_name);
    let _ = writeln!(header, "# logical_cores: {}", info.logical_cores);
    let _ = writeln!(header, "# ram_total_mb: {}", info.total_ram_mb);
    let _ = writeln!(header, "# gpu: {}", config.gpu_name);
    for note in &config.notes {
        let _ = writeln!(header, "# {note}");
    }
    let _ = writeln!(
        header,
        "# cpu columns are percentages of the WHOLE machine (all logical cores)"
    );
    let _ = writeln!(
        header,
        "# render_avg_ms is the time from the first draw call to glFinish: an estimate of the \
         GPU frame time (OpenGL 2.1 has no timer query); empty when not measured"
    );
    let _ = writeln!(
        header,
        "t_s,unix_ms,fps,frame_avg_ms,frame_worst_ms,over_20ms,over_33ms,render_avg_ms,\
         submit_avg_ms,ticks_per_s,game_cpu_pct,sys_cpu_pct,game_ram_mb,sys_ram_used_mb,\
         sys_ram_total_mb,vram_free_mb"
    );
    if writer.write_all(header.as_bytes()).is_err() || writer.flush().is_err() {
        return (None, None);
    }
    (Some(writer), Some(path))
}

/// Body of the telemetry thread: sample twice a second, write a row each second.
fn worker_loop(shared: &Shared, mut csv: Option<BufWriter<File>>, started: Instant) {
    let mut sampler = SysSampler::new();
    // The first reading only primes the counters; its CPU figures are zero.
    let _ = sampler.sample();
    let mut window_start = Instant::now();
    let mut cycle = 0_u32;
    let mut sequence = 0_u64;
    while !shared.stop.load(Ordering::Relaxed) {
        std::thread::park_timeout(SAMPLE_PERIOD);
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        // `park_timeout` may wake early; wait out the rest of the period.
        if window_start.elapsed() < SAMPLE_PERIOD / 2 {
            continue;
        }
        let sample = sampler.sample();
        sequence += 1;
        if let Ok(mut guard) = shared.sample.lock() {
            *guard = (sequence, sample);
        }
        cycle += 1;
        if cycle >= SAMPLES_PER_ROW {
            cycle = 0;
            let window = window_start.elapsed();
            window_start = Instant::now();
            write_row(&mut csv, shared, &sample, started, window);
        }
    }
    // The last, partial window is worth keeping: a crash analysis starts there.
    if window_start.elapsed() > Duration::from_millis(200) {
        let sample = sampler.sample();
        write_row(&mut csv, shared, &sample, started, window_start.elapsed());
    }
    if let Some(writer) = csv.as_mut() {
        let _ = writer.flush();
    }
}

/// Drains the frame counters and appends one CSV row.
// Counters of one second fit an `f64` exactly.
#[allow(clippy::cast_precision_loss)]
fn write_row(
    csv: &mut Option<BufWriter<File>>,
    shared: &Shared,
    sample: &SysSample,
    started: Instant,
    window: Duration,
) {
    let frames = shared.frames.swap(0, Ordering::Relaxed);
    let wall_us = shared.wall_us.swap(0, Ordering::Relaxed);
    let submit_us = shared.submit_us.swap(0, Ordering::Relaxed);
    let render_us = shared.render_us.swap(0, Ordering::Relaxed);
    let render_frames = shared.render_frames.swap(0, Ordering::Relaxed);
    let worst_us = shared.worst_us.swap(0, Ordering::Relaxed);
    let hitches = shared.hitches.swap(0, Ordering::Relaxed);
    let stalls = shared.stalls.swap(0, Ordering::Relaxed);
    let ticks = shared.ticks.swap(0, Ordering::Relaxed);
    let Some(writer) = csv.as_mut() else {
        return;
    };
    let seconds = window.as_secs_f64().max(0.001);
    let per_frame = |total_us: u64, count: u64| {
        if count == 0 {
            0.0
        } else {
            total_us as f64 / count as f64 / 1_000.0
        }
    };
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let mut row = String::with_capacity(160);
    let _ = write!(
        row,
        "{:.1},{unix_ms},{:.1},{:.2},{:.2},{hitches},{stalls},",
        started.elapsed().as_secs_f64(),
        frames as f64 / seconds,
        per_frame(wall_us, frames),
        f64::from(worst_us) / 1_000.0,
    );
    if render_frames > 0 {
        let _ = write!(row, "{:.2}", per_frame(render_us, render_frames));
    }
    let free_kb = shared.vram_free_kb.load(Ordering::Relaxed);
    let _ = write!(
        row,
        ",{:.2},{:.1},{:.1},{:.1},{:.0},{:.0},{:.0},",
        per_frame(submit_us, frames),
        ticks as f64 / seconds,
        sample.proc_cpu,
        sample.sys_cpu,
        sample.proc_ram_mb,
        sample.sys_ram_used_mb,
        sample.sys_ram_total_mb,
    );
    if free_kb > 0 {
        let _ = write!(row, "{}", free_kb / 1024);
    }
    row.push('\n');
    // The buffered writer only touches the disk when its 8 KiB fill up, plus the
    // explicit flush below: a row per second, so a crash loses at most a second.
    let _ = writer.write_all(row.as_bytes());
    let _ = writer.flush();
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // tests collect results in vectors
mod tests {
    use super::*;

    #[test]
    fn the_ring_reads_oldest_first_and_overwrites() {
        let mut ring = Ring::<3>::new();
        assert!(ring.is_empty());
        for value in [1.0, 2.0, 3.0, 4.0] {
            ring.push(value);
        }
        assert_eq!(ring.len(), 3);
        assert_eq!(
            (ring.get(0), ring.get(1), ring.get(2), ring.get(3)),
            (Some(2.0), Some(3.0), Some(4.0), None)
        );
        assert_eq!(ring.last(), Some(4.0));
        assert!((ring.max() - 4.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_ring_stores_zero_for_a_bad_reading() {
        let mut ring = Ring::<2>::new();
        ring.push(f32::NAN);
        ring.push(f32::INFINITY);
        assert_eq!((ring.get(0), ring.get(1)), (Some(0.0), Some(0.0)));
    }

    #[test]
    fn f3_cycles_off_compact_full_off() {
        let mut mode = PanelMode::Off;
        let mut seen = Vec::new();
        for _ in 0..4 {
            mode = mode.next();
            seen.push(mode);
        }
        assert_eq!(
            seen,
            [
                PanelMode::Compact,
                PanelMode::Full,
                PanelMode::Off,
                PanelMode::Compact
            ]
        );
    }

    fn config(directory: PathBuf, autostart: bool) -> TelemetryConfig {
        TelemetryConfig {
            directory,
            autostart,
            gpu_name: String::from("test gpu"),
            notes: vec![String::from("note: unit test")],
            probe_vram: false,
        }
    }

    #[test]
    fn nothing_runs_until_the_panel_opens() {
        let directory = std::env::temp_dir().join("openstrike_telemetry_idle");
        let _ = std::fs::remove_dir_all(&directory);
        let mut telemetry = Telemetry::new(config(directory.clone(), false));
        assert!(!telemetry.active());
        telemetry.push_frame(FrameSample::default());
        assert!(
            telemetry.frames().is_empty(),
            "frames are ignored while off"
        );
        assert!(!directory.exists(), "no file is created while off");
    }

    #[test]
    fn a_run_leaves_a_csv_with_header_and_rows() {
        let directory =
            std::env::temp_dir().join(format!("openstrike_telemetry_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let path = {
            let mut telemetry = Telemetry::new(config(directory.clone(), true));
            assert!(telemetry.active());
            let begun = Instant::now();
            while begun.elapsed() < Duration::from_millis(1_300) {
                telemetry.push_frame(FrameSample {
                    frame_ms: 16.6,
                    submit_ms: 1.0,
                    render_ms: 4.0,
                    ticks: 1,
                });
                telemetry.refresh();
                std::thread::sleep(Duration::from_millis(16));
            }
            assert!(telemetry.report().is_some(), "a report after half a second");
            assert!(!telemetry.cpu_system().is_empty());
            telemetry.csv_path().expect("csv path").to_path_buf()
        };
        // Dropping the telemetry joined the thread and flushed the file.
        let text = std::fs::read_to_string(&path).expect("csv");
        assert!(text.contains("# gpu: test gpu"));
        assert!(text.contains("# note: unit test"));
        let header = text
            .lines()
            .find(|line| line.starts_with("t_s,"))
            .expect("column header");
        let columns = header.split(',').count();
        let rows: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with('#') && !line.starts_with("t_s,"))
            .collect();
        assert!(!rows.is_empty(), "at least one row: {text}");
        for row in rows {
            assert_eq!(row.split(',').count(), columns, "row shape: {row}");
        }
        let _ = std::fs::remove_dir_all(&directory);
    }
}
