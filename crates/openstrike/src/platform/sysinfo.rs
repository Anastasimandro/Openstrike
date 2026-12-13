// Copyright (c) 2026 OpenStrike Project
// sysinfo.rs is part of OpenStrike.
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

//! CPU and memory of the whole machine and of the game process, for the debug
//! panel (`telemetry`).
//!
//! No crate is added: Linux reads `/proc`, Windows calls five functions of
//! `kernel32` (all present on Windows 7 SP1) through a hand-written `extern`
//! block. This is the only module besides `gl.rs` that contains `unsafe`, and
//! only the Windows block does.
//!
//! Both CPU figures are **percentages of the whole machine** (every logical core
//! counts), the way the Windows Task Manager shows them: a game that keeps one
//! core of a dual-core i3 fully busy reads 50 %.
//!
//! The sampler is meant to run on the telemetry thread, never in the frame.
#![allow(unsafe_code)]

/// Facts about the machine that do not change while the game runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaticInfo {
    /// Marketing name of the processor, or `"unknown CPU"`.
    pub cpu_name: String,
    /// Logical cores the operating system schedules on.
    pub logical_cores: u32,
    /// Installed RAM in mebibytes (`0` when unknown).
    pub total_ram_mb: u32,
    /// `"Windows"`, `"Linux"` or `"other"`.
    pub os: &'static str,
}

/// One measurement of the machine and of the game process.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SysSample {
    /// CPU use of the whole machine, `0..=100`.
    pub sys_cpu: f32,
    /// CPU use of this process as a share of the whole machine, `0..=100`.
    pub proc_cpu: f32,
    /// Physical memory the process holds (working set / RSS), in mebibytes.
    pub proc_ram_mb: f32,
    /// Physical memory in use on the machine, in mebibytes.
    pub sys_ram_used_mb: f32,
    /// Physical memory installed, in mebibytes.
    pub sys_ram_total_mb: f32,
}

/// Cumulative CPU counters, in the unit the operating system uses.
#[derive(Clone, Copy, Debug, Default)]
struct Counters {
    /// Time every core spent busy plus idle.
    system_total: u64,
    /// Time every core spent idle.
    system_idle: u64,
    /// Time this process spent running, user plus kernel.
    process: u64,
}

/// Keeps the previous counters, because a CPU percentage is a difference.
#[derive(Debug, Default)]
pub struct SysSampler {
    previous: Option<Counters>,
}

impl SysSampler {
    /// A sampler with no history: the first [`Self::sample`] reports `0` CPU.
    #[must_use]
    pub const fn new() -> Self {
        Self { previous: None }
    }

    /// Reads the counters and returns the use since the previous call.
    pub fn sample(&mut self) -> SysSample {
        let now = read_counters();
        let mut sample = read_memory();
        if let (Some(before), Some(now)) = (self.previous, now) {
            let total = now.system_total.saturating_sub(before.system_total);
            if total > 0 {
                let idle = now
                    .system_idle
                    .saturating_sub(before.system_idle)
                    .min(total);
                let process = now.process.saturating_sub(before.process).min(total);
                sample.sys_cpu = percent(total - idle, total);
                sample.proc_cpu = percent(process, total);
            }
        }
        self.previous = now;
        sample
    }
}

// Counter deltas of a sampling window fit an `f64` exactly.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    ((part as f64 / whole as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// Facts about the machine; cheap enough to call once at start-up.
#[must_use]
pub fn static_info() -> StaticInfo {
    let logical_cores = std::thread::available_parallelism()
        .map_or(1, |count| u32::try_from(count.get()).unwrap_or(1));
    StaticInfo {
        cpu_name: cpu_name(),
        logical_cores,
        total_ram_mb: total_ram_mb(),
        os: if cfg!(windows) {
            "Windows"
        } else if cfg!(target_os = "linux") {
            "Linux"
        } else {
            "other"
        },
    }
}

// ---------------------------------------------------------------------------
// Linux
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
mod platform {
    use super::{Counters, SysSample};

    /// Sum of the first `count` numbers after the `cpu` label of `/proc/stat`.
    pub fn counters() -> Option<Counters> {
        let stat = std::fs::read_to_string("/proc/stat").ok()?;
        let line = stat.lines().find(|line| line.starts_with("cpu "))?;
        let fields: Vec<u64> = line
            .split_ascii_whitespace()
            .skip(1)
            .filter_map(|field| field.parse().ok())
            .collect();
        if fields.len() < 5 {
            return None;
        }
        // user nice system idle iowait irq softirq steal; guest time is already
        // inside user, so it is not added twice.
        let total: u64 = fields.iter().take(8).sum();
        let idle = fields[3] + fields[4];

        let process = std::fs::read_to_string("/proc/self/stat").ok()?;
        // The command name sits in parentheses and may hold spaces: split after
        // the last `)`. Then: state ppid pgrp session tty tpgid flags minflt
        // cminflt majflt cmajflt utime stime.
        let rest = &process[process.rfind(')')? + 1..];
        let mut parts = rest.split_ascii_whitespace();
        let utime: u64 = parts.nth(11)?.parse().ok()?;
        let stime: u64 = parts.next()?.parse().ok()?;
        Some(Counters {
            system_total: total,
            system_idle: idle,
            process: utime + stime,
        })
    }

    /// Reads one `Key:   value kB` line of a `/proc` file, in kibibytes.
    fn kilobytes(text: &str, key: &str) -> Option<f32> {
        let line = text.lines().find(|line| line.starts_with(key))?;
        line.split_ascii_whitespace().nth(1)?.parse::<f32>().ok()
    }

    pub fn memory() -> SysSample {
        let mut sample = SysSample::default();
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            let total = kilobytes(&meminfo, "MemTotal:").unwrap_or(0.0);
            let available = kilobytes(&meminfo, "MemAvailable:").unwrap_or(total);
            sample.sys_ram_total_mb = total / 1024.0;
            sample.sys_ram_used_mb = (total - available).max(0.0) / 1024.0;
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            sample.proc_ram_mb = kilobytes(&status, "VmRSS:").unwrap_or(0.0) / 1024.0;
        }
        sample
    }

    pub fn cpu_name() -> String {
        std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|info| {
                info.lines()
                    .find(|line| line.starts_with("model name"))
                    .and_then(|line| line.split_once(':'))
                    .map(|(_, name)| name.trim().to_owned())
            })
            .unwrap_or_else(|| String::from("unknown CPU"))
    }
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod platform {
    use super::{Counters, SysSample};

    /// `FILETIME`: a 64-bit count of 100 ns ticks split in two halves.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn ticks(self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    /// `MEMORYSTATUSEX`.
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    /// `PROCESS_MEMORY_COUNTERS`.
    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(
            process: isize,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
        fn K32GetProcessMemoryInfo(
            process: isize,
            counters: *mut ProcessMemoryCounters,
            size: u32,
        ) -> i32;
    }

    pub fn counters() -> Option<Counters> {
        let (mut idle, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // SAFETY: the three pointers address live, writable `FILETIME`s.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        let (mut creation, mut exit, mut process_kernel, mut process_user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // SAFETY: `GetCurrentProcess` returns a pseudo-handle that needs no
        // closing; the four pointers address live, writable `FILETIME`s.
        let ok = unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut creation,
                &mut exit,
                &mut process_kernel,
                &mut process_user,
            )
        };
        if ok == 0 {
            return None;
        }
        // The kernel time already includes the idle time.
        Some(Counters {
            system_total: kernel.ticks() + user.ticks(),
            system_idle: idle.ticks(),
            process: process_kernel.ticks() + process_user.ticks(),
        })
    }

    // Megabytes of RAM fit an `f32` mantissa with room to spare.
    #[allow(clippy::cast_precision_loss)]
    pub fn memory() -> SysSample {
        let mut sample = SysSample::default();
        let mut status = MemoryStatusEx {
            length: u32::try_from(core::mem::size_of::<MemoryStatusEx>()).unwrap_or(0),
            ..MemoryStatusEx::default()
        };
        // SAFETY: `status` is writable and its `length` field holds its size.
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
            let total = status.total_phys as f64 / 1_048_576.0;
            let available = status.avail_phys as f64 / 1_048_576.0;
            sample.sys_ram_total_mb = total as f32;
            sample.sys_ram_used_mb = (total - available).max(0.0) as f32;
        }
        let mut counters = ProcessMemoryCounters {
            cb: u32::try_from(core::mem::size_of::<ProcessMemoryCounters>()).unwrap_or(0),
            ..ProcessMemoryCounters::default()
        };
        // SAFETY: `counters` is writable and `cb` holds its size; the pseudo
        // handle of the current process needs no closing.
        let ok =
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
        if ok != 0 {
            sample.proc_ram_mb = (counters.working_set_size as f64 / 1_048_576.0) as f32;
        }
        sample
    }

    pub fn cpu_name() -> String {
        // Windows sets this variable for every process, e.g. "Intel64 Family 6
        // Model 37 Stepping 5, GenuineIntel".
        std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| String::from("unknown CPU"))
    }
}

// ---------------------------------------------------------------------------
// Anything else
// ---------------------------------------------------------------------------

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::{Counters, SysSample};

    pub fn counters() -> Option<Counters> {
        None
    }

    pub fn memory() -> SysSample {
        SysSample::default()
    }

    pub fn cpu_name() -> String {
        String::from("unknown CPU")
    }
}

fn read_counters() -> Option<Counters> {
    platform::counters()
}

fn read_memory() -> SysSample {
    platform::memory()
}

fn cpu_name() -> String {
    platform::cpu_name()
}

fn total_ram_mb() -> u32 {
    // Truncation to whole mebibytes is intended.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = platform::memory().sys_ram_total_mb as u32;
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_clamped_and_safe_on_zero() {
        assert!(percent(5, 0).abs() < f32::EPSILON);
        assert!((percent(50, 100) - 50.0).abs() < 1e-4);
        assert!((percent(500, 100) - 100.0).abs() < 1e-4);
    }

    #[test]
    fn the_static_info_names_the_machine() {
        let info = static_info();
        assert!(info.logical_cores >= 1);
        assert!(!info.cpu_name.is_empty());
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn a_busy_loop_shows_up_in_the_process_cpu() {
        let mut sampler = SysSampler::new();
        let first = sampler.sample();
        assert!(first.proc_ram_mb > 0.0, "the process holds some memory");
        assert!(first.sys_ram_total_mb > 0.0);
        let started = std::time::Instant::now();
        let mut sink = 0_u64;
        while started.elapsed() < std::time::Duration::from_millis(400) {
            sink = std::hint::black_box(sink.wrapping_add(1));
        }
        let second = sampler.sample();
        assert!(
            second.proc_cpu > 0.0,
            "a busy thread must register: {second:?}"
        );
        assert!(second.sys_cpu >= second.proc_cpu * 0.5, "{second:?}");
        assert!(second.sys_cpu <= 100.0 && second.proc_cpu <= 100.0);
    }
}
