// Copyright (c) 2026 OpenStrike Project
// window.rs is part of OpenStrike.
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

//! SDL2 window and OpenGL 2.1 context (`M-7`).
//!
//! The order is fixed by SDL and documented in `05_REFERENCIA_LIBS.md` §3:
//! GL attributes → window → context → `gl::load_with` → `VSync`. Loading the
//! GL entry points before the context exists silently yields null pointers on
//! every driver, which is the mistake listed in `sistemas/01` §9.
//!
//! `Window` owns the context as its first field so that `Drop` deletes the
//! context before the window it draws into.

use core::fmt;

use sdl2::video::{GLContext, SwapInterval, Window as SdlWindow};
use sdl2::{EventPump, Sdl, TimerSubsystem, VideoSubsystem};

use super::gl;

/// Window width of the game and of the smoke test (`1280×720`).
pub const WINDOW_WIDTH: u32 = 1280;

/// Window height of the game and of the smoke test.
pub const WINDOW_HEIGHT: u32 = 720;

/// OpenGL version the game asks SDL for (`05_REFERENCIA_LIBS.md` §4).
pub const GL_CONTEXT_VERSION: (u8, u8) = (2, 1);

/// Depth buffer size in bits (`depth 24`).
pub const DEPTH_BITS: u8 = 24;

/// The window, the video subsystem or the GL context could not be created.
#[derive(Debug)]
pub enum WindowError {
    /// `SDL_Init` failed.
    Init(String),
    /// The video subsystem is unavailable.
    Video(String),
    /// The window could not be created (no display, bad size, …).
    Build(String),
    /// The GL 2.1 context could not be created.
    Context(String),
    /// The event pump could not be created.
    Events(String),
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Init(message) => write!(f, "SDL init failed: {message}"),
            Self::Video(message) => write!(f, "SDL video subsystem failed: {message}"),
            Self::Build(message) => write!(f, "window creation failed: {message}"),
            Self::Context(message) => write!(f, "GL context creation failed: {message}"),
            Self::Events(message) => write!(f, "event pump creation failed: {message}"),
        }
    }
}

impl std::error::Error for WindowError {}

/// The SDL2 window with its OpenGL 2.1 context, ready for a renderer.
pub struct Window {
    // Declaration order is drop order: the context must go before the window.
    context: GLContext,
    drawable: SdlWindow,
    video: VideoSubsystem,
    timer: Option<TimerSubsystem>,
    sdl: Sdl,
    title: String,
}

impl Window {
    /// Opens a `1280×720` OpenGL 2.1 window, centred, with `VSync` requested.
    ///
    /// The context is created and made current by SDL, so [`Self::load_gl`]
    /// can run immediately afterwards.
    pub fn new(title: &str) -> Result<Self, WindowError> {
        Self::with_size(title, WINDOW_WIDTH, WINDOW_HEIGHT)
    }

    /// Same as [`Self::new`] with an explicit size (used by the tests).
    pub fn with_size(title: &str, width: u32, height: u32) -> Result<Self, WindowError> {
        let sdl = sdl2::init().map_err(WindowError::Init)?;
        let video = sdl.video().map_err(WindowError::Video)?;

        // Attributes BEFORE the window: SDL reads them when it creates it.
        let attributes = video.gl_attr();
        attributes.set_context_version(GL_CONTEXT_VERSION.0, GL_CONTEXT_VERSION.1);
        attributes.set_double_buffer(true);
        attributes.set_depth_size(DEPTH_BITS);

        let window = video
            .window(title, width, height)
            .opengl()
            .position_centered()
            .build()
            .map_err(|error| WindowError::Build(error.to_string()))?;
        let context = window.gl_create_context().map_err(WindowError::Context)?;

        // The swap interval needs the context. Late-swap tearing (`-1`) goes first:
        // when a frame misses the refresh it swaps at once instead of waiting
        // for the next one, so a GPU that is a little too slow shows 55 fps and
        // not a vsync that snaps 60 to 30. A driver without the extension
        // refuses it and plain vsync is asked next; a driver that refuses both
        // leaves the game running at the swap rate of the compositor (`D-39`
        // spirit: the renderer never aborts for a missing feature).
        if video
            .gl_set_swap_interval(SwapInterval::LateSwapTearing)
            .is_err()
        {
            if let Err(message) = video.gl_set_swap_interval(SwapInterval::VSync) {
                log::warn!("VSync is not available: {message}");
            }
        }
        // `SDL_Delay` raises the timer resolution of Windows, which a plain
        // `Sleep` does not: the frame pacer sleeps through it (`None` only when
        // SDL has no timer, and then the pacer spins).
        let timer = sdl.timer().ok();

        Ok(Self {
            context,
            drawable: window,
            video,
            timer,
            sdl,
            title: title.to_owned(),
        })
    }

    /// Resolves the GL entry points and logs the driver version.
    ///
    /// Must run once, after the constructor (the context is already current).
    pub fn load_gl(&self) {
        gl::load_with(|name| self.video.gl_get_proc_address(name).cast());
        log::info!(
            "OpenGL {} on {}",
            gl::version_string(),
            gl::renderer_string()
        );
    }

    /// Current drawing size in pixels (the drawable size, not the window size).
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        self.drawable.size()
    }

    /// Presents the back buffer.
    pub fn swap(&self) {
        self.drawable.gl_swap_window();
    }

    /// The swap interval the driver reports after the request of the
    /// constructor: `Immediate` means that no vsync is holding the frame rate.
    #[must_use]
    pub fn swap_interval(&self) -> SwapInterval {
        self.video.gl_get_swap_interval()
    }

    /// Refresh rate of the display the window is on, `60` when SDL cannot say.
    #[must_use]
    pub fn refresh_rate(&self) -> u32 {
        let index = self.drawable.display_index().unwrap_or(0);
        match self.video.current_display_mode(index) {
            Ok(mode) if mode.refresh_rate > 0 => u32::try_from(mode.refresh_rate).unwrap_or(60),
            _ => 60,
        }
    }

    /// Replaces the title of the window; a title with an interior NUL is ignored.
    pub fn set_title(&mut self, title: &str) {
        // SDL copies the text, so this allocates once per call: the loop calls
        // it once per second, never per frame.
        let _ = self.drawable.set_title(title);
    }

    /// Sleeps for `milliseconds` through the SDL timer, or yields when SDL has none.
    pub fn delay_ms(&self, milliseconds: u32) {
        match &self.timer {
            Some(timer) => timer.delay(milliseconds),
            None => std::thread::yield_now(),
        }
    }

    /// Text of the system clipboard, if it holds any.
    #[must_use]
    pub fn clipboard_text(&self) -> Option<String> {
        self.video.clipboard().clipboard_text().ok()
    }

    /// Replaces the system clipboard; returns whether the system accepted it.
    #[must_use]
    pub fn set_clipboard_text(&self, text: &str) -> bool {
        self.video.clipboard().set_clipboard_text(text).is_ok()
    }

    /// Creates the event pump used by the loop and by the smoke test.
    pub fn event_pump(&self) -> Result<EventPump, WindowError> {
        self.sdl.event_pump().map_err(WindowError::Events)
    }

    /// Enables or disables the relative mouse mode of the first-person view.
    pub fn set_relative_mouse(&self, enabled: bool) {
        self.sdl.mouse().set_relative_mouse_mode(enabled);
    }

    /// Whether the GL context owned by this window is current on this thread.
    #[must_use]
    pub fn is_context_current(&self) -> bool {
        self.context.is_current()
    }
}

impl fmt::Debug for Window {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size();
        f.debug_struct("Window")
            .field("title", &self.title)
            .field("width", &width)
            .field("height", &height)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // Pinning the values is the purpose of the test.
    #[allow(clippy::assertions_on_constants)]
    fn window_defaults_match_the_guide() {
        assert_eq!(WINDOW_WIDTH, 1280);
        assert_eq!(WINDOW_HEIGHT, 720);
        assert_eq!(GL_CONTEXT_VERSION, (2, 1));
        assert_eq!(DEPTH_BITS, 24);
    }
}
