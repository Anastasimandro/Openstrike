// Copyright (c) 2026 OpenStrike Project
// file_log.rs is part of OpenStrike.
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

//! File logger and panic hook (task `M-9`).
//!
//! A Windows release build is a GUI application, so `stdout` and `stderr` are
//! invisible to the player (finding A.7 of `03_CODIGO_MAP.md`). Everything
//! worth keeping therefore goes to `openstrike.log` next to the executable,
//! and a panic leaves `crash.txt` there as well.
//!
//! Both writes are best effort: a read-only folder degrades to the console,
//! never to an aborted game (the spirit of `D-39`).
//!
//! The log is **truncated at start-up** — that is the "rotation by truncation"
//! of the `M-9` scope: one run replaces the file of the previous run, and the
//! first record is the version line of [`crate`]-level `main`.
//!
//! Nothing here runs inside the loop: the tick and the frame log nothing in a
//! release build (`D-40`).

use std::fmt::Write as FmtWrite;
use std::fs::File;
use std::io::Write as IoWrite;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};

/// Log file written next to the executable.
pub const LOG_FILE: &str = "openstrike.log";

/// Crash report that a panic leaves next to the executable.
pub const CRASH_FILE: &str = "crash.txt";

/// Largest record level stored in the file: start-up and failures only.
const MAX_LEVEL: LevelFilter = LevelFilter::Info;

/// Logger that appends to the one file opened by [`init`].
struct FileLogger {
    file: Mutex<Option<File>>,
}

/// The single logger `log::set_logger` accepts.
static LOGGER: FileLogger = FileLogger {
    file: Mutex::new(None),
};

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // A poisoned lock means another thread panicked while logging: the
        // record is dropped instead of panicking inside the logger.
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        if let Some(file) = guard.as_mut() {
            let _ = writeln!(
                file,
                "[{}] {}: {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        if let Some(file) = guard.as_mut() {
            let _ = file.flush();
        }
    }
}

/// Directory of the running executable, or `.` when it cannot be resolved.
#[must_use]
pub fn executable_directory() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Opens `openstrike.log` next to the executable, truncating the previous run.
///
/// Returns `false` when the file cannot be created, so the caller can fall
/// back to the console logger of a development build.
pub fn init() -> bool {
    let path = executable_directory().join(LOG_FILE);
    let Ok(file) = File::create(&path) else {
        eprintln!("OpenStrike: cannot write '{}'", path.display());
        return false;
    };
    if let Ok(mut guard) = LOGGER.file.lock() {
        *guard = Some(file);
    }
    // A second call keeps the first logger; the file is open either way, so
    // the records of this process are not lost when the call fails.
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(MAX_LEVEL);
    true
}

/// Installs a panic hook that writes `crash.txt`, then runs the old hook.
///
/// The report is written before the default hook speaks to the console, so a
/// build without a console still leaves evidence of the crash.
// `std::panic::set_hook` takes an owned `Box<dyn Fn>`, so this one `Box::new`
// cannot be avoided. It runs once at start-up, never in the loop, which is the
// kind of allocation the project rule allows (`AGENTS.md` §4).
#[allow(clippy::disallowed_methods)]
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = crash_report(info);
        let path = executable_directory().join(CRASH_FILE);
        if std::fs::write(&path, report.as_bytes()).is_err() {
            eprintln!("OpenStrike: cannot write '{}'", path.display());
        }
        previous(info);
    }));
}

/// Text of the crash report: version, thread, location and message.
fn crash_report(info: &std::panic::PanicHookInfo<'_>) -> String {
    let mut report = String::new();
    let _ = writeln!(
        report,
        "OpenStrike {} panic report",
        env!("CARGO_PKG_VERSION")
    );
    let _ = writeln!(
        report,
        "thread: {}",
        std::thread::current().name().unwrap_or("<unnamed>")
    );
    if let Some(location) = info.location() {
        let _ = writeln!(report, "location: {location}");
    }
    let _ = writeln!(report, "message: {}", panic_message(info));
    let _ = writeln!(report, "note: run with RUST_BACKTRACE=1 for a backtrace");
    report
}

/// Message of a panic payload, as text.
fn panic_message(info: &std::panic::PanicHookInfo<'_>) -> String {
    info.payload()
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| String::from("non-string panic payload"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reports_have_fixed_names() {
        assert_eq!(LOG_FILE, "openstrike.log");
        assert_eq!(CRASH_FILE, "crash.txt");
    }

    #[test]
    fn the_executable_directory_is_absolute_or_the_current_one() {
        let directory = executable_directory();
        assert!(
            directory.is_absolute() || directory == Path::new("."),
            "unexpected directory {directory:?}"
        );
    }
}
