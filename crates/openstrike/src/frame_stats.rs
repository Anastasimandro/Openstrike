// Copyright (c) 2026 OpenStrike Project
// frame_stats.rs is part of OpenStrike.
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

//! Frame-rate measurement and pacing of the windowed loop.
//!
//! The renderer's CPU side is cheap and steady (a headless probe measured a
//! median of 0.23 ms and a 99th percentile of 0.55 ms per frame), so an unstable
//! frame rate comes from how frames are *presented*: a swap interval the driver
//! ignores, a vsync that snaps 60 fps to 30, or a GPU that cannot keep up. This
//! module gives the loop the two tools to see and to tame that:
//!
//! * [`FrameStats`] keeps the last [`SAMPLES`] frame times on the stack and
//!   reports frames per second, the average, the 99th percentile and the worst
//!   frame, plus a whole-run summary for the log.
//! * [`FramePacer`] holds a frame rate when no vsync does it.
//!
//! Nothing here allocates: the title text is built in a [`StackText`].

use std::fmt;
use std::time::{Duration, Instant};

/// Frame times kept for the rolling report (about four seconds at 60 fps).
pub const SAMPLES: usize = 256;

/// Longest frame time that is recorded, in milliseconds. A breakpoint or a
/// desktop switch would otherwise poison the average of the whole run.
const MAX_SAMPLE_MS: f32 = 1_000.0;

/// Frames longer than this count as a visible hitch (below 50 fps).
const HITCH_MS: f32 = 20.0;

/// Frames longer than this count as a stall (below 30 fps).
const STALL_MS: f32 = 33.4;

/// Rolling statistics of the last [`SAMPLES`] frames.
#[derive(Clone, Debug)]
pub struct FrameStats {
    ring: [f32; SAMPLES],
    filled: usize,
    next: usize,
    frames: u64,
    total_ms: f64,
    worst_ms: f32,
    hitches: u64,
    stalls: u64,
}

impl Default for FrameStats {
    fn default() -> Self {
        Self::new()
    }
}

/// What the last [`SAMPLES`] frames looked like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameReport {
    /// Frames per second of the average frame.
    pub fps: f32,
    /// Average frame time in milliseconds.
    pub avg_ms: f32,
    /// 99th percentile of the frame times: the "1 % low" frame.
    pub p99_ms: f32,
    /// Slowest frame of the window.
    pub max_ms: f32,
}

/// What a whole run looked like, for the log written at exit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunSummary {
    /// Frames recorded.
    pub frames: u64,
    /// Average frame time in milliseconds.
    pub avg_ms: f32,
    /// Slowest frame in milliseconds.
    pub worst_ms: f32,
    /// Frames slower than 20 ms.
    pub hitches: u64,
    /// Frames slower than 33.4 ms.
    pub stalls: u64,
}

impl FrameStats {
    /// An empty window.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ring: [0.0; SAMPLES],
            filled: 0,
            next: 0,
            frames: 0,
            total_ms: 0.0,
            worst_ms: 0.0,
            hitches: 0,
            stalls: 0,
        }
    }

    /// Records one frame time in milliseconds. A negative or non-finite value is
    /// ignored; an enormous one is clamped.
    pub fn record(&mut self, frame_ms: f32) {
        if !frame_ms.is_finite() || frame_ms < 0.0 {
            return;
        }
        let frame_ms = frame_ms.min(MAX_SAMPLE_MS);
        self.ring[self.next] = frame_ms;
        self.next = (self.next + 1) % SAMPLES;
        self.filled = (self.filled + 1).min(SAMPLES);
        self.frames += 1;
        self.total_ms += f64::from(frame_ms);
        self.worst_ms = self.worst_ms.max(frame_ms);
        if frame_ms > HITCH_MS {
            self.hitches += 1;
        }
        if frame_ms > STALL_MS {
            self.stalls += 1;
        }
    }

    /// Report of the frames in the window, or `None` before the first frame.
    #[must_use]
    // The window holds at most 256 samples, far below 2^24.
    #[allow(clippy::cast_precision_loss)]
    pub fn report(&self) -> Option<FrameReport> {
        if self.filled == 0 {
            return None;
        }
        let mut sorted = [0.0_f32; SAMPLES];
        let window = &mut sorted[..self.filled];
        window.copy_from_slice(&self.ring[..self.filled]);
        window.sort_unstable_by(f32::total_cmp);
        let sum: f32 = window.iter().sum();
        let avg_ms = sum / self.filled as f32;
        // Nearest-rank percentile: the sample under which 99 % of the window sits.
        let rank = (self.filled * 99).div_ceil(100).max(1);
        Some(FrameReport {
            fps: if avg_ms > 0.0 { 1_000.0 / avg_ms } else { 0.0 },
            avg_ms,
            p99_ms: window[rank - 1],
            max_ms: window[self.filled - 1],
        })
    }

    /// Summary of every frame recorded so far, or `None` before the first.
    #[must_use]
    // The average of a run fits an f32 with room to spare.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn summary(&self) -> Option<RunSummary> {
        if self.frames == 0 {
            return None;
        }
        Some(RunSummary {
            frames: self.frames,
            avg_ms: (self.total_ms / self.frames as f64) as f32,
            worst_ms: self.worst_ms,
            hitches: self.hitches,
            stalls: self.stalls,
        })
    }
}

/// Holds a frame rate when the swap interval does not.
///
/// It keeps a *deadline* that moves by one period per frame, so a late frame is
/// followed by a short wait rather than by a drift, and a long stall does not
/// leave a burst of catch-up frames behind it.
#[derive(Clone, Copy, Debug)]
pub struct FramePacer {
    period: Duration,
    deadline: Instant,
}

impl FramePacer {
    /// A pacer for `hertz` frames per second (clamped to `10..=1000`).
    #[must_use]
    pub fn new(hertz: u32, now: Instant) -> Self {
        let period = Duration::from_nanos(1_000_000_000 / u64::from(hertz.clamp(10, 1_000)));
        Self {
            period,
            deadline: now + period,
        }
    }

    /// Time left until the current frame may end; zero when it is overdue.
    #[must_use]
    pub fn remaining(&self, now: Instant) -> Duration {
        self.deadline.saturating_duration_since(now)
    }

    /// Starts the next frame at `now`: the deadline moves by one period, or is
    /// re-based on `now` when the frame was more than a period late.
    pub fn advance(&mut self, now: Instant) {
        let next = self.deadline + self.period;
        self.deadline = if next > now { next } else { now + self.period };
    }

    /// Length of one frame.
    #[must_use]
    pub const fn period(&self) -> Duration {
        self.period
    }
}

/// A fixed-capacity text buffer that implements [`fmt::Write`] without a heap.
///
/// Text that does not fit is cut at a character boundary, never an error: a
/// window title is not worth an abort.
#[derive(Clone, Debug)]
pub struct StackText<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Default for StackText<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> StackText<N> {
    /// An empty buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    /// The text written so far.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Only whole `&str`s are copied in, cut at a character boundary, so the
        // bytes are always valid UTF-8; the fallback is unreachable.
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> fmt::Write for StackText<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = N - self.len;
        let mut take = text.len().min(room);
        while !text.is_char_boundary(take) {
            take -= 1;
        }
        self.bytes[self.len..self.len + take].copy_from_slice(&text.as_bytes()[..take]);
        self.len += take;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the statistics are exact on these inputs

    use std::fmt::Write;

    use super::*;

    #[test]
    fn an_empty_window_has_no_report() {
        let stats = FrameStats::new();
        assert!(stats.report().is_none());
        assert!(stats.summary().is_none());
    }

    #[test]
    fn a_steady_60_fps_reports_60_fps() {
        let mut stats = FrameStats::new();
        for _ in 0..120 {
            stats.record(16.0);
        }
        let report = stats.report().expect("frames were recorded");
        assert_eq!(report.avg_ms, 16.0);
        assert_eq!(report.p99_ms, 16.0);
        assert_eq!(report.max_ms, 16.0);
        assert_eq!(report.fps, 62.5);
    }

    #[test]
    fn the_p99_sees_a_hitch_that_the_average_hides() {
        let mut stats = FrameStats::new();
        for frame in 0..200 {
            // Two frames in a hundred take 50 ms, the rest 10 ms.
            stats.record(if frame % 50 == 0 { 50.0 } else { 10.0 });
        }
        let report = stats.report().expect("frames were recorded");
        assert!(report.avg_ms < 12.0, "the average stays low");
        assert_eq!(report.p99_ms, 50.0, "the 1 % low shows the stall");
        assert_eq!(report.max_ms, 50.0);
    }

    #[test]
    fn the_window_forgets_old_frames_but_the_summary_does_not() {
        let mut stats = FrameStats::new();
        stats.record(900.0);
        for _ in 0..SAMPLES {
            stats.record(8.0);
        }
        let report = stats.report().expect("frames were recorded");
        assert_eq!(report.max_ms, 8.0, "the slow frame left the window");
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.frames, 257);
        assert_eq!(summary.worst_ms, 900.0);
        assert_eq!(summary.stalls, 1);
        assert_eq!(summary.hitches, 1);
    }

    #[test]
    fn bad_samples_are_ignored_or_clamped() {
        let mut stats = FrameStats::new();
        stats.record(f32::NAN);
        stats.record(f32::INFINITY);
        stats.record(-4.0);
        assert!(stats.summary().is_none(), "nothing valid was recorded");
        stats.record(5_000_000.0);
        assert_eq!(stats.summary().expect("one frame").worst_ms, MAX_SAMPLE_MS);
    }

    #[test]
    fn the_pacer_waits_until_its_deadline() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(100, start);
        assert_eq!(pacer.period(), Duration::from_millis(10));
        assert_eq!(pacer.remaining(start), Duration::from_millis(10));
        let later = start + Duration::from_millis(4);
        assert_eq!(pacer.remaining(later), Duration::from_millis(6));
        assert_eq!(
            pacer.remaining(start + Duration::from_millis(11)),
            Duration::ZERO
        );
        pacer.advance(start + Duration::from_millis(10));
        assert_eq!(
            pacer.remaining(start + Duration::from_millis(10)),
            Duration::from_millis(10),
            "the deadline moved by exactly one period"
        );
    }

    #[test]
    fn a_long_stall_does_not_leave_a_burst_of_catch_up_frames() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(100, start);
        let after_stall = start + Duration::from_millis(500);
        pacer.advance(after_stall);
        assert_eq!(
            pacer.remaining(after_stall),
            Duration::from_millis(10),
            "the deadline is re-based on the late frame"
        );
    }

    #[test]
    fn stack_text_formats_without_a_heap_and_cuts_at_a_character() {
        let mut text = StackText::<16>::new();
        write!(text, "{} fps", 143).expect("fits");
        assert_eq!(text.as_str(), "143 fps");
        let mut small = StackText::<4>::new();
        write!(small, "ab\u{e9}\u{e9}").expect("a cut is not an error");
        assert_eq!(small.as_str(), "ab\u{e9}", "never a half character");
    }
}
