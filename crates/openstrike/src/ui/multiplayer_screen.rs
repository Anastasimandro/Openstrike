// Copyright (c) 2026 OpenStrike Project
// multiplayer_screen.rs is part of OpenStrike.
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

//! Multiplayer menu of task `12c`.
//!
//! The screen has two paths: **Create match** (bind the host on a UDP port,
//! show the IP, the port and the session token to share) and **Join match**
//! (address or hostname, port, token, name). The network work is the host and
//! client state machines of `13a-2`; this module only maps their states and
//! rejection reasons to messages of `multiplayer/05_CONEXION_NAT_RECONEXION.md`
//! §5. Every `service` call is non-blocking, so the renderer never stalls while
//! the connection is in progress and a manual retry is one key press.
//!
//! The token comes from `getrandom` (`D-19`), is shown only to the host to
//! share over a private channel, and is never written to a log or a broadcast.
//! The optional invite code is random too and does not derive from the token;
//! it identifies the session and does not authenticate.
//!
//! The panel is one shape batch plus cached text lines built in stack buffers,
//! so an open screen allocates nothing per frame.

// The layout works in pixel coordinates far below 2^24, so both f32
// conversions are exact, and the panel draws in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `12c` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// Like `menu.rs`, no `f32::mul_add`: `04_REFERENCIA_C99.md` §6 rules FMA out
// and one arithmetic path keeps the same pixels on every CPU.
#![allow(clippy::suboptimal_flops)]

use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Instant;

use openstrike::renderer::draw2d::{rect_quad, Quad};
use openstrike::renderer::Renderer;
use openstrike_core::fixed::FixedStr;
use openstrike_core::net::protocol::{ConnectionStatus, Token, TOKEN_LEN};
use openstrike_net::{
    ClientSession, ClientState, HandshakeError, HostSession, TransportError, HOST_SLOT,
};

/// Smallest accepted UDP port in the menu (same rule as `settings::MIN_PORT`).
pub const MP_MIN_PORT: u16 = 1024;

/// Capacity of the player name, matching the 31-byte field of `PKT_CONEXION`.
pub const MP_NAME_MAX: usize = 31;

/// Capacity of the map path field.
pub const MP_MAP_MAX: usize = 64;

/// Capacity of the join address or hostname field.
pub const MP_ADDR_MAX: usize = 64;

/// Capacity of a port field in characters.
pub const MP_PORT_MAX: usize = 5;

/// Length of the token in hexadecimal characters (16 bytes).
pub const MP_TOKEN_HEX_LEN: usize = TOKEN_LEN * 2;

/// Length of the invite code in characters (3 random bytes).
pub const MP_INVITE_LEN: usize = 6;

/// Capacity of one text line of the panel.
pub const MP_LINE_MAX: usize = 96;

/// Border colour of the panel.
pub const MP_BG: [f32; 4] = [0.03, 0.04, 0.06, 0.90];

/// Border colour of the panel.
pub const MP_BORDER: [f32; 4] = [0.95, 0.55, 0.18, 0.95];

/// Colour of the title.
pub const MP_TITLE: [f32; 4] = [1.0, 0.72, 0.32, 1.0];

/// Main text colour.
pub const MP_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Secondary text colour.
pub const MP_DIM: [f32; 4] = [0.62, 0.64, 0.68, 1.0];

/// Colour of a connection error.
pub const MP_ERROR: [f32; 4] = [1.0, 0.42, 0.32, 1.0];

/// Colour of a successful connection.
pub const MP_OK: [f32; 4] = [0.35, 0.90, 0.45, 1.0];

/// Unselected button background.
pub const MP_BUTTON: [f32; 4] = [0.08, 0.09, 0.12, 0.94];

/// Focused button background.
pub const MP_BUTTON_FOCUS: [f32; 4] = [0.95, 0.45, 0.10, 0.96];

/// Border of an unselected button.
pub const MP_BUTTON_BORDER: [f32; 4] = [0.45, 0.46, 0.50, 0.90];

/// Highlight of the focused text field.
pub const MP_FIELD_FOCUS: [f32; 4] = [1.0, 1.0, 1.0, 0.10];

/// Width of the panel, in pixels.
pub const MP_PANEL_WIDTH: f32 = 540.0;

/// Height of the panel, in pixels.
pub const MP_PANEL_HEIGHT: f32 = 500.0;

/// Outer margin between the panel and the drawable edge, in pixels.
pub const MP_MARGIN: f32 = 24.0;

/// Inner padding of the panel, in pixels.
pub const MP_PADDING: f32 = 20.0;

/// Vertical distance from the panel top to the first row, in pixels.
pub const MP_ROW_Y0: f32 = 66.0;

/// Height of one row, in pixels.
pub const MP_ROW_STEP: f32 = 28.0;

/// Height of a button, in pixels.
pub const MP_BUTTON_HEIGHT: f32 = 28.0;

/// Sub-page of the multiplayer screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The two actions: Create match and Join match.
    Choose,
    /// Create a match: name, port, map.
    Create,
    /// Join a match: address, port, token, name.
    Join,
}

impl Page {
    /// Number of editable fields on the page.
    #[must_use]
    pub const fn field_count(self) -> usize {
        match self {
            Self::Choose => 0,
            Self::Create => 3,
            Self::Join => 4,
        }
    }

    /// Number of focusable items: fields plus buttons.
    #[must_use]
    pub const fn item_count(self) -> usize {
        match self {
            Self::Choose => 2,
            Self::Create => 4,
            Self::Join => 5,
        }
    }

    /// Label of the action button; empty on [`Page::Choose`].
    #[must_use]
    pub const fn button_label(self) -> &'static str {
        match self {
            Self::Choose => "",
            Self::Create => "CREATE MATCH",
            Self::Join => "JOIN MATCH",
        }
    }

    /// Labels of the editable fields in draw order.
    #[must_use]
    pub const fn field_labels(self) -> &'static [&'static str] {
        match self {
            Self::Choose => &[],
            Self::Create => &["Name", "Port", "Map"],
            Self::Join => &["Address", "Port", "Token", "Name"],
        }
    }
}

/// Reason a connection attempt failed, mapped from a rejection of `13a-2` or
/// a local error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionError {
    /// The UDP port could not be bound.
    PortInUse(u16),
    /// Another socket error while binding the host.
    BindFailed,
    /// The port field is outside `1024..=65535`.
    InvalidPort,
    /// The player name is empty.
    InvalidName,
    /// The address or hostname did not resolve to an IPv4 address.
    InvalidAddress,
    /// The token is not 32 hexadecimal characters.
    InvalidToken,
    /// The map field is empty.
    InvalidMap,
    /// The system CSPRNG failed to make a session token.
    TokenGeneration,
    /// Protocol version mismatch (`VERSION_INCOMPATIBLE`).
    VersionIncompatible,
    /// Wrong session token (`TOKEN_INVALIDO`).
    WrongToken,
    /// No remote player slot left (`HOST_LLENO`).
    HostFull,
    /// No answer from the host in five seconds (`TIMEOUT`).
    Timeout,
    /// The host closed the match (`HOST_CERRADO`).
    HostClosed,
    /// A socket or `ENet` error.
    Transport,
}

impl ConnectionError {
    /// Clear message shown in the panel (`multiplayer/05` §5).
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::PortInUse(_) => "Could not open that UDP port. Change the port.",
            Self::BindFailed => "Could not open the network socket.",
            Self::InvalidPort => "Port must be between 1024 and 65535.",
            Self::InvalidName => "Enter a player name.",
            Self::InvalidAddress => "Invalid address or hostname.",
            Self::InvalidToken => "Token must be 32 hexadecimal characters.",
            Self::InvalidMap => "Enter a map name.",
            Self::TokenGeneration => "Could not generate a session token.",
            Self::VersionIncompatible => "Different game version. Update the game.",
            Self::WrongToken => "Wrong session token.",
            Self::HostFull => "Session full; try again in a few seconds.",
            Self::Timeout => "The host does not respond.",
            Self::HostClosed => "The host closed the match.",
            Self::Transport => "Network error.",
        }
    }
}

/// Connection state shown at the top of the active page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    /// No attempt active, or editable after an error.
    Idle,
    /// Hosting on `port` and waiting for a remote player.
    Hosting {
        /// UDP port the host listens on.
        port: u16,
    },
    /// The client is connecting or waiting for the host reply.
    Connecting,
    /// Accepted in a session: slot 0 is the host itself.
    Connected {
        /// Player slot assigned by the host.
        slot: u8,
    },
    /// The last attempt failed; a manual retry is allowed.
    Error(ConnectionError),
}

impl ConnectionState {
    /// `true` while a session is active and the fields are read-only.
    #[must_use]
    pub const fn is_locked(self) -> bool {
        matches!(
            self,
            Self::Hosting { .. } | Self::Connecting | Self::Connected { .. }
        )
    }
}

/// One single-line text field of the screen.
#[derive(Clone, Copy, Debug)]
struct Input<const N: usize> {
    text: FixedStr<N>,
}

impl<const N: usize> Input<N> {
    const fn new() -> Self {
        Self {
            text: FixedStr::new(),
        }
    }

    fn set(&mut self, text: &str) {
        self.text.clear();
        let _ = self.text.push_str(text);
    }

    fn push_char(&mut self, ch: char) -> bool {
        if ch.is_control() || ch.is_whitespace() {
            return false;
        }
        self.text.push_char(ch)
    }

    fn backspace(&mut self) {
        let Some((index, _)) = self.text.as_str().char_indices().next_back() else {
            return;
        };
        let mut trimmed = FixedStr::<N>::new();
        if let Some(prefix) = self.text.as_str().get(..index) {
            let _ = trimmed.push_str(prefix);
        }
        self.text = trimmed;
    }
}

/// State of the multiplayer menu, including the active host or client session.
pub struct MultiplayerScreen {
    open: bool,
    page: Page,
    focus: usize,
    create_name: Input<MP_NAME_MAX>,
    create_port: Input<MP_PORT_MAX>,
    create_map: Input<MP_MAP_MAX>,
    join_addr: Input<MP_ADDR_MAX>,
    join_port: Input<MP_PORT_MAX>,
    join_token: Input<MP_TOKEN_HEX_LEN>,
    join_name: Input<MP_NAME_MAX>,
    state: ConnectionState,
    host: Option<HostSession>,
    client: Option<ClientSession>,
    token_hex: FixedStr<MP_TOKEN_HEX_LEN>,
    invite_code: FixedStr<MP_INVITE_LEN>,
    host_ip: FixedStr<16>,
    host_port: u16,
    clock: Instant,
}

impl MultiplayerScreen {
    /// Closed screen on the Choose page with placeholder defaults.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open: false,
            page: Page::Choose,
            focus: 0,
            create_name: Input::new(),
            create_port: Input::new(),
            create_map: Input::new(),
            join_addr: Input::new(),
            join_port: Input::new(),
            join_token: Input::new(),
            join_name: Input::new(),
            state: ConnectionState::Idle,
            host: None,
            client: None,
            token_hex: FixedStr::new(),
            invite_code: FixedStr::new(),
            host_ip: FixedStr::new(),
            host_port: 0,
            clock: Instant::now(),
        }
    }

    /// Opens the screen on the Choose page with the values of `settings`.
    pub fn open(&mut self, player_name: &str, port: u16, last_ip: &str, map: &str) {
        self.open = true;
        self.page = Page::Choose;
        self.focus = 0;
        self.state = ConnectionState::Idle;
        self.host = None;
        self.client = None;
        self.token_hex.clear();
        self.invite_code.clear();
        self.host_ip.clear();
        self.create_name.set(player_name);
        set_u16(&mut self.create_port.text, port);
        self.create_map.set(map);
        self.join_name.set(player_name);
        set_u16(&mut self.join_port.text, port);
        if last_ip.is_empty() {
            self.join_addr.set("127.0.0.1");
        } else {
            self.join_addr.set(last_ip);
        }
        self.join_token.text.clear();
    }

    /// `true` while the screen owns the menu frame and the input.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the screen and releases any session.
    pub fn close(&mut self) {
        self.open = false;
        self.host = None;
        self.client = None;
        self.state = ConnectionState::Idle;
        self.token_hex.clear();
        self.invite_code.clear();
    }

    /// Current page (unit tests).
    #[cfg(test)]
    #[must_use]
    pub const fn page(&self) -> Page {
        self.page
    }

    /// Current connection state (unit tests).
    #[cfg(test)]
    #[must_use]
    pub const fn state(&self) -> ConnectionState {
        self.state
    }

    /// Focused item index (unit tests).
    #[cfg(test)]
    #[must_use]
    pub const fn focus(&self) -> usize {
        self.focus
    }

    /// Token in hexadecimal, as shown to the host; empty when not hosting.
    #[cfg(test)]
    #[must_use]
    pub fn token_hex(&self) -> &str {
        self.token_hex.as_str()
    }

    /// Invite code of the hosted session; identifies only, never authenticates.
    #[cfg(test)]
    #[must_use]
    pub fn invite_code(&self) -> &str {
        self.invite_code.as_str()
    }

    /// Host IP and port to share, when hosting.
    #[must_use]
    pub fn host_endpoint(&self) -> (&str, u16) {
        (self.host_ip.as_str(), self.host_port)
    }

    /// Handles Escape: closes on Choose, cancels the session and returns to
    /// Choose on the other pages. Returns `true` when the screen closed.
    pub fn escape(&mut self) -> bool {
        match self.page {
            Page::Choose => {
                self.close();
                true
            }
            Page::Create | Page::Join => {
                self.host = None;
                self.client = None;
                self.state = ConnectionState::Idle;
                self.token_hex.clear();
                self.invite_code.clear();
                self.page = Page::Choose;
                self.focus = 0;
                false
            }
        }
    }

    /// Moves the focus to the next item, wrapping around.
    pub fn focus_next(&mut self) {
        if self.locked() {
            return;
        }
        let count = self.page.item_count();
        self.focus = (self.focus + 1) % count;
    }

    /// Moves the focus to the previous item, wrapping around.
    pub fn focus_prev(&mut self) {
        if self.locked() {
            return;
        }
        let count = self.page.item_count();
        self.focus = (self.focus + count - 1) % count;
    }

    fn locked(&self) -> bool {
        self.state.is_locked()
    }

    /// Typing a character into the focused field.
    pub fn push_char(&mut self, ch: char) {
        if self.locked() || self.focus >= self.page.field_count() {
            return;
        }
        match (self.page, self.focus) {
            (Page::Create, 0) => {
                self.create_name.push_char(ch);
            }
            (Page::Create, 1) => {
                if ch.is_ascii_digit() {
                    self.create_port.push_char(ch);
                }
            }
            (Page::Create, 2) => {
                self.create_map.push_char(ch);
            }
            (Page::Join, 0) => {
                self.join_addr.push_char(ch);
            }
            (Page::Join, 1) => {
                if ch.is_ascii_digit() {
                    self.join_port.push_char(ch);
                }
            }
            (Page::Join, 2) => {
                if ch.is_ascii_hexdigit() {
                    self.join_token.push_char(ch.to_ascii_uppercase());
                }
            }
            (Page::Join, 3) => {
                self.join_name.push_char(ch);
            }
            _ => {}
        }
    }

    /// Backspace in the focused field.
    pub fn backspace(&mut self) {
        if self.locked() || self.focus >= self.page.field_count() {
            return;
        }
        match (self.page, self.focus) {
            (Page::Create, 0) => self.create_name.backspace(),
            (Page::Create, 1) => self.create_port.backspace(),
            (Page::Create, 2) => self.create_map.backspace(),
            (Page::Join, 0) => self.join_addr.backspace(),
            (Page::Join, 1) => self.join_port.backspace(),
            (Page::Join, 2) => self.join_token.backspace(),
            (Page::Join, 3) => self.join_name.backspace(),
            _ => {}
        }
    }

    /// Enter: on a field moves to the next item; on a button runs its action.
    pub fn activate(&mut self) {
        if self.locked() {
            return;
        }
        match self.page {
            Page::Choose => {
                if self.focus == 0 {
                    self.goto(Page::Create);
                } else {
                    self.goto(Page::Join);
                }
            }
            Page::Create => {
                if self.focus >= self.page.field_count() {
                    self.submit_create();
                } else {
                    self.focus_next();
                }
            }
            Page::Join => {
                if self.focus >= self.page.field_count() {
                    self.submit_join();
                } else {
                    self.focus_next();
                }
            }
        }
    }

    fn goto(&mut self, page: Page) {
        self.page = page;
        self.focus = 0;
        self.state = ConnectionState::Idle;
        self.host = None;
        self.client = None;
    }

    fn submit_create(&mut self) {
        if self.create_name.text.as_str().is_empty() {
            self.state = ConnectionState::Error(ConnectionError::InvalidName);
            return;
        }
        if self.create_map.text.as_str().is_empty() {
            self.state = ConnectionState::Error(ConnectionError::InvalidMap);
            return;
        }
        let Some(port) = parse_port(self.create_port.text.as_str()) else {
            self.state = ConnectionState::Error(ConnectionError::InvalidPort);
            return;
        };
        self.focus = self.page.field_count();
        let _ = self.start_host(port);
    }

    fn submit_join(&mut self) {
        if self.join_name.text.as_str().is_empty() {
            self.state = ConnectionState::Error(ConnectionError::InvalidName);
            return;
        }
        let Some(port) = parse_port(self.join_port.text.as_str()) else {
            self.state = ConnectionState::Error(ConnectionError::InvalidPort);
            return;
        };
        let Some(token) = parse_token(self.join_token.text.as_str()) else {
            self.state = ConnectionState::Error(ConnectionError::InvalidToken);
            return;
        };
        let Some(addr) = resolve_address(self.join_addr.text.as_str(), port) else {
            self.state = ConnectionState::Error(ConnectionError::InvalidAddress);
            return;
        };
        self.focus = self.page.field_count();
        let name = self.join_name.text.as_str();
        match ClientSession::connect(token, name, 0, addr, 0) {
            Ok(client) => {
                self.client = Some(client);
                self.host = None;
                self.clock = Instant::now();
                self.state = ConnectionState::Connecting;
            }
            Err(HandshakeError::InvalidName) => {
                self.state = ConnectionState::Error(ConnectionError::InvalidName);
            }
            Err(HandshakeError::Transport(_)) => {
                self.state = ConnectionState::Error(ConnectionError::Transport);
            }
        }
    }

    /// Binds a host on `port` with a fresh random token.
    ///
    /// Returns `false` and sets the error state when the port cannot be bound
    /// or the system CSPRNG fails.
    fn start_host(&mut self, port: u16) -> bool {
        let mut bytes = [0_u8; TOKEN_LEN];
        if getrandom::getrandom(&mut bytes).is_err() {
            self.state = ConnectionState::Error(ConnectionError::TokenGeneration);
            return false;
        }
        let token = Token::from_bytes(bytes);
        match HostSession::on_port(token, port) {
            Ok(host) => {
                self.host_port = host.local_addr().port();
                self.host_ip = detect_local_ip();
                self.token_hex = token_to_hex(&token);
                self.invite_code = generate_invite();
                self.host = Some(host);
                self.client = None;
                self.clock = Instant::now();
                self.state = ConnectionState::Hosting {
                    port: self.host_port,
                };
                true
            }
            Err(err) => {
                self.state = ConnectionState::Error(bind_error(&err, port));
                false
            }
        }
    }

    /// Polls the active session without blocking and updates the shown state.
    ///
    /// Must be called once per frame while the screen is open. It never waits
    /// on the network, so the renderer keeps running during a connection.
    pub fn service(&mut self) {
        if !self.open {
            return;
        }
        let now = self.now_ms();
        self.service_host(now);
        self.service_client(now);
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.clock.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn service_host(&mut self, now: u64) {
        let outcome = {
            let Some(host) = self.host.as_mut() else {
                return;
            };
            if host.service(now).is_err() {
                Some(ConnectionState::Error(ConnectionError::Transport))
            } else if host.player_count() > 0 {
                Some(ConnectionState::Connected { slot: HOST_SLOT })
            } else {
                Some(ConnectionState::Hosting {
                    port: host.local_addr().port(),
                })
            }
        };
        if let Some(state) = outcome {
            if matches!(state, ConnectionState::Error(_)) {
                self.host = None;
            }
            self.state = state;
        }
    }

    fn service_client(&mut self, now: u64) {
        let was_connected = matches!(self.state, ConnectionState::Connected { .. });
        let outcome = {
            let Some(client) = self.client.as_mut() else {
                return;
            };
            if client.service(now).is_err() {
                Some((ConnectionState::Error(ConnectionError::Transport), true))
            } else {
                match client.state() {
                    ClientState::Idle => None,
                    ClientState::Connecting { .. } | ClientState::Handshaking { .. } => {
                        Some((ConnectionState::Connecting, false))
                    }
                    ClientState::Accepted { slot, .. } => {
                        Some((ConnectionState::Connected { slot }, false))
                    }
                    ClientState::Rejected { status, .. } => {
                        Some((ConnectionState::Error(error_for_status(status)), true))
                    }
                    ClientState::TimedOut => {
                        Some((ConnectionState::Error(ConnectionError::Timeout), true))
                    }
                    ClientState::Disconnected => {
                        let error = if was_connected {
                            ConnectionError::HostClosed
                        } else {
                            ConnectionError::Timeout
                        };
                        Some((ConnectionState::Error(error), true))
                    }
                }
            }
        };
        if let Some((state, release)) = outcome {
            self.state = state;
            if release {
                self.client = None;
            }
        }
    }

    /// Draws the panel after the menu scene. Returns the draw calls added.
    pub fn draw(&self, renderer: &mut Renderer) -> u32 {
        let (width, height) = renderer.size();
        let (width_f, height_f) = (width as f32, height as f32);
        let left = ((width_f - MP_PANEL_WIDTH) * 0.5).max(MP_MARGIN);
        let top = ((height_f - MP_PANEL_HEIGHT) * 0.5).max(MP_MARGIN);
        let before = renderer.draw_calls();
        let buttons = self.button_quads(left, top);
        {
            let shapes = renderer.begin_2d();
            shapes.rect(left, top, MP_PANEL_WIDTH, MP_PANEL_HEIGHT, MP_BG);
            shapes.border(left, top, MP_PANEL_WIDTH, MP_PANEL_HEIGHT, 2.0, MP_BORDER);
            if self.focus < self.page.field_count() && !self.locked() {
                let y = top + MP_ROW_Y0 + self.focus as f32 * MP_ROW_STEP - 2.0;
                shapes.rect(
                    left + MP_PADDING * 0.5,
                    y,
                    MP_PANEL_WIDTH - MP_PADDING,
                    MP_ROW_STEP - 2.0,
                    MP_FIELD_FOCUS,
                );
            }
            for (index, quad) in buttons.iter().enumerate() {
                let (x, y, w, h) = bounds(*quad);
                let selected = self.button_focused(index, buttons.len());
                shapes.rect(
                    x,
                    y,
                    w,
                    h,
                    if selected { MP_BUTTON_FOCUS } else { MP_BUTTON },
                );
                shapes.border(
                    x,
                    y,
                    w,
                    h,
                    1.0,
                    if selected {
                        MP_BORDER
                    } else {
                        MP_BUTTON_BORDER
                    },
                );
            }
        }
        renderer.end_2d();

        let _ = renderer.draw_text_large(
            self.title(),
            px(left + MP_PADDING),
            px(top + 16.0),
            MP_TITLE,
        );
        self.draw_body(renderer, left, top, &buttons);
        let _ = renderer.draw_text(
            "Tab/Up/Down select   Enter confirm   Esc back",
            px(left + MP_PADDING),
            px(top + MP_PANEL_HEIGHT - 34.0),
            MP_DIM,
        );
        renderer.draw_calls().saturating_sub(before)
    }

    fn title(&self) -> &'static str {
        match self.page {
            Page::Choose => "MULTIPLAYER",
            Page::Create => "CREATE MATCH",
            Page::Join => "JOIN MATCH",
        }
    }

    fn button_focused(&self, index: usize, count: usize) -> bool {
        if self.locked() {
            return false;
        }
        match self.page {
            Page::Choose => self.focus == index,
            Page::Create | Page::Join => {
                self.focus >= self.page.field_count() && index + 1 == count
            }
        }
    }

    /// Button quads of the current page: two on Choose, one on the others.
    fn button_quads(&self, left: f32, top: f32) -> [Quad; 2] {
        let x = left + MP_PADDING;
        let w = MP_PANEL_WIDTH - MP_PADDING * 2.0;
        let first_row = match self.page {
            Page::Choose => 1,
            Page::Create | Page::Join => self.page.field_count() + 1,
        };
        let first = rect_quad(
            x,
            top + MP_ROW_Y0 + first_row as f32 * MP_ROW_STEP,
            w,
            MP_BUTTON_HEIGHT,
        );
        let second = if self.page == Page::Choose {
            rect_quad(x, top + MP_ROW_Y0 + 2.0 * MP_ROW_STEP, w, MP_BUTTON_HEIGHT)
        } else {
            rect_quad(0.0, 0.0, 0.0, 0.0)
        };
        [first, second]
    }

    #[allow(clippy::too_many_lines)] // one block per page keeps the layout together
    fn draw_body(&self, renderer: &mut Renderer, left: f32, top: f32, buttons: &[Quad; 2]) {
        let text_x = px(left + MP_PADDING);
        let row_y = |row: usize| px(top + MP_ROW_Y0 + row as f32 * MP_ROW_STEP);
        let mut line = FixedStr::<MP_LINE_MAX>::new();

        match self.page {
            Page::Choose => {
                let _ = renderer.draw_text("Choose how to play:", text_x, row_y(0), MP_DIM);
                for (index, label) in ["CREATE MATCH", "JOIN MATCH"].iter().enumerate() {
                    if let Some(quad) = buttons.get(index) {
                        draw_button_text(renderer, *quad, label, index);
                    }
                }
                self.draw_status_line(renderer, text_x, row_y(4), &mut line);
                let _ = renderer.draw_text(
                    "No server list and no NAT punch. LAN, Radmin or direct IP.",
                    text_x,
                    row_y(6),
                    MP_DIM,
                );
            }
            Page::Create => {
                self.draw_fields(renderer, text_x, &row_y, left, top);
                if let Some(quad) = buttons.first() {
                    draw_button_text(renderer, *quad, self.page.button_label(), 0);
                }
                if let Some(host) = self.host.as_ref() {
                    let _ = line.push_str("SHARE  IP ");
                    let _ = line.push_str(self.host_ip.as_str());
                    let _ = line.push_str("  PORT ");
                    push_u32(&mut line, u32::from(self.host_port));
                    let _ = renderer.draw_text(line.as_str(), text_x, row_y(6), MP_TEXT);

                    line.clear();
                    let _ = line.push_str("TOKEN  ");
                    let _ = line.push_str(self.token_hex.as_str());
                    let _ = renderer.draw_text(line.as_str(), text_x, row_y(7), MP_TEXT);

                    line.clear();
                    let _ = line.push_str("INVITE  ");
                    let _ = line.push_str(self.invite_code.as_str());
                    let _ = line.push_str("  (identifies the session, not a password)");
                    let _ = renderer.draw_text(line.as_str(), text_x, row_y(8), MP_DIM);

                    self.draw_status_line(renderer, text_x, row_y(9), &mut line);
                    let _ = renderer.draw_text(
                        "Share IP, port and token privately. No encryption.",
                        text_x,
                        row_y(11),
                        MP_DIM,
                    );
                    if let Some(player) = (1..=9).find_map(|slot| host.remote_player(slot)) {
                        line.clear();
                        let _ = line.push_str("Player ");
                        let _ = line.push_str(player.name.as_str());
                        let _ = line.push_str(" joined");
                        let _ = renderer.draw_text(line.as_str(), text_x, row_y(12), MP_OK);
                    }
                } else {
                    self.draw_status_line(renderer, text_x, row_y(6), &mut line);
                    let _ = renderer.draw_text(
                        "Share the port and token; no encryption.",
                        text_x,
                        row_y(8),
                        MP_DIM,
                    );
                }
            }
            Page::Join => {
                self.draw_fields(renderer, text_x, &row_y, left, top);
                if let Some(quad) = buttons.first() {
                    draw_button_text(renderer, *quad, self.page.button_label(), 0);
                }
                self.draw_status_line(renderer, text_x, row_y(7), &mut line);
                let hint = match self.state {
                    ConnectionState::Error(_) => "Enter to retry, or edit a field and try again.",
                    ConnectionState::Idle => "Enter the host IP/port and the token.",
                    _ => "Connecting does not block the game.",
                };
                let _ = renderer.draw_text(hint, text_x, row_y(8), MP_DIM);

                let _ = renderer.draw_text(
                    "No encryption: traffic is visible on the network.",
                    text_x,
                    row_y(10),
                    MP_DIM,
                );
            }
        }
    }

    fn draw_fields(
        &self,
        renderer: &mut Renderer,
        text_x: i32,
        row_y: &impl Fn(usize) -> i32,
        _left: f32,
        _top: f32,
    ) {
        let mut line = FixedStr::<MP_LINE_MAX>::new();
        for (index, label) in self.page.field_labels().iter().enumerate() {
            line.clear();
            let focused = self.focus == index && !self.locked();
            let _ = line.push_str(if focused { "> " } else { "  " });
            let _ = line.push_str(label);
            let _ = line.push_str(": ");
            let _ = line.push_str(self.field_value(index));
            let color = if focused { MP_TEXT } else { MP_DIM };
            let _ = renderer.draw_text(line.as_str(), text_x, row_y(index), color);
        }
    }

    fn draw_status_line(
        &self,
        renderer: &mut Renderer,
        text_x: i32,
        y: i32,
        line: &mut FixedStr<MP_LINE_MAX>,
    ) {
        line.clear();
        let color = match self.state {
            ConnectionState::Idle => MP_DIM,
            ConnectionState::Hosting { port } => {
                let _ = line.push_str("Waiting for a player on port ");
                push_u32(line, u32::from(port));
                MP_DIM
            }
            ConnectionState::Connecting => {
                let _ = line.push_str("Connecting...");
                MP_DIM
            }
            ConnectionState::Connected { slot } => {
                if slot == HOST_SLOT && self.host.is_some() {
                    let _ = line.push_str("Connected: a player joined the match");
                } else {
                    let _ = line.push_str("Connected in slot ");
                    push_u32(line, u32::from(slot));
                }
                MP_OK
            }
            ConnectionState::Error(error) => {
                let _ = line.push_str("Error: ");
                let _ = line.push_str(error.message());
                MP_ERROR
            }
        };
        if !line.as_str().is_empty() {
            let _ = renderer.draw_text(line.as_str(), text_x, y, color);
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match (self.page, index) {
            (Page::Create, 0) => self.create_name.text.as_str(),
            (Page::Create, 1) => self.create_port.text.as_str(),
            (Page::Create, 2) => self.create_map.text.as_str(),
            (Page::Join, 0) => self.join_addr.text.as_str(),
            (Page::Join, 1) => self.join_port.text.as_str(),
            (Page::Join, 2) => self.join_token.text.as_str(),
            (Page::Join, 3) => self.join_name.text.as_str(),
            _ => "",
        }
    }
}

impl Default for MultiplayerScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// Draws the centred label of one button.
fn draw_button_text(renderer: &mut Renderer, quad: Quad, label: &str, index: usize) {
    let (x, y, w, h) = bounds(quad);
    let (text_w, text_h) = renderer.measure_text(label);
    let color = if index < 2 { MP_TEXT } else { MP_DIM };
    let _ = renderer.draw_text(
        label,
        px(x + (w - text_w as f32) * 0.5),
        px(y + (h - text_h as f32) * 0.5),
        color,
    );
}

/// Maps a host rejection of `13a-2` to the menu error of `multiplayer/05` §5.
#[must_use]
pub const fn error_for_status(status: ConnectionStatus) -> ConnectionError {
    match status {
        ConnectionStatus::Accepted | ConnectionStatus::Timeout => ConnectionError::Timeout,
        ConnectionStatus::VersionIncompatible => ConnectionError::VersionIncompatible,
        ConnectionStatus::TokenInvalid => ConnectionError::WrongToken,
        ConnectionStatus::HostFull => ConnectionError::HostFull,
        ConnectionStatus::InvalidName => ConnectionError::InvalidName,
    }
}

/// Maps a bind failure to the menu error.
fn bind_error(err: &TransportError, port: u16) -> ConnectionError {
    match err {
        TransportError::Bind(io) if io.kind() == std::io::ErrorKind::AddrInUse => {
            ConnectionError::PortInUse(port)
        }
        TransportError::Bind(_) | TransportError::Host(_) => ConnectionError::BindFailed,
        _ => ConnectionError::Transport,
    }
}

/// Parses the port field: `1024..=65535`.
fn parse_port(text: &str) -> Option<u16> {
    let port = text.parse::<u16>().ok()?;
    (port >= MP_MIN_PORT).then_some(port)
}

/// Resolves an IPv4 address or hostname and port (v1 is IPv4 only).
fn resolve_address(host: &str, port: u16) -> Option<SocketAddr> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(ip) = trimmed.parse::<Ipv4Addr>() {
        return Some(SocketAddr::from((ip, port)));
    }
    (trimmed, port)
        .to_socket_addrs()
        .ok()?
        .find(SocketAddr::is_ipv4)
}

/// Formats a token as 32 uppercase hexadecimal characters.
#[must_use]
pub fn token_to_hex(token: &Token) -> FixedStr<MP_TOKEN_HEX_LEN> {
    let mut out = FixedStr::new();
    for byte in token.as_bytes() {
        let _ = out.push_char(hex_char(byte >> 4));
        let _ = out.push_char(hex_char(byte & 0x0f));
    }
    out
}

/// Parses 32 hexadecimal characters (case-insensitive) into a token.
#[must_use]
pub fn parse_token(text: &str) -> Option<Token> {
    let bytes = text.as_bytes();
    if bytes.len() != MP_TOKEN_HEX_LEN {
        return None;
    }
    let mut token = [0_u8; TOKEN_LEN];
    for (index, slot) in token.iter_mut().enumerate() {
        let high = hex_value(*bytes.get(index * 2)?)?;
        let low = hex_value(*bytes.get(index * 2 + 1)?)?;
        *slot = (high << 4) | low;
    }
    Some(Token::from_bytes(token))
}

/// One hexadecimal character for a nibble.
#[inline]
const fn hex_char(nibble: u8) -> char {
    match nibble & 0x0f {
        0..=9 => (b'0' + (nibble & 0x0f)) as char,
        value => (b'A' + (value - 10)) as char,
    }
}

/// Nibble value of an ASCII hexadecimal character.
#[inline]
const fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Random invite code that identifies the session and never derives from the
/// token (`multiplayer/05` §3).
fn generate_invite() -> FixedStr<MP_INVITE_LEN> {
    let mut out = FixedStr::new();
    let mut bytes = [0_u8; 3];
    if getrandom::getrandom(&mut bytes).is_err() {
        return out;
    }
    for byte in bytes {
        let _ = out.push_char(hex_char(byte >> 4));
        let _ = out.push_char(hex_char(byte & 0x0f));
    }
    out
}

/// Best guess of the LAN IPv4 address to show to the host.
fn detect_local_ip() -> FixedStr<16> {
    let mut out = FixedStr::new();
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("10.255.255.255:1").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                if let IpAddr::V4(ip) = addr.ip() {
                    let octets = ip.octets();
                    for (index, octet) in octets.iter().enumerate() {
                        if index > 0 {
                            let _ = out.push_char('.');
                        }
                        push_u32(&mut out, u32::from(*octet));
                    }
                }
            }
        }
    }
    if out.is_empty() {
        let _ = out.push_str("127.0.0.1");
    }
    out
}

/// Writes a small unsigned number into `out`.
fn push_u32<const N: usize>(out: &mut FixedStr<N>, mut value: u32) {
    if value == 0 {
        let _ = out.push_char('0');
        return;
    }
    let mut digits = [0_u8; 10];
    let mut count = 0;
    while value > 0 {
        digits[count] = b'0' + (value % 10) as u8;
        count += 1;
        value /= 10;
    }
    for index in (0..count).rev() {
        let _ = out.push_char(char::from(digits[index]));
    }
}

/// Writes a `u16` into a fixed text field.
fn set_u16<const N: usize>(out: &mut FixedStr<N>, value: u16) {
    out.clear();
    push_u32(out, u32::from(value));
}

/// Position and size of an axis-aligned rectangle quad.
#[inline]
fn bounds(quad: Quad) -> (f32, f32, f32, f32) {
    let left = quad.corners[0][0];
    let top = quad.corners[0][1];
    (
        left,
        top,
        quad.corners[2][0] - left,
        quad.corners[2][1] - top,
    )
}

/// Pixel index of a coordinate, rounded to the nearest pixel.
#[inline]
fn px(value: f32) -> i32 {
    if value.is_finite() {
        value.round() as i32
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use std::net::{SocketAddr, SocketAddrV4};
    use std::thread;
    use std::time::Duration;

    use super::*;

    fn clear_field(screen: &mut MultiplayerScreen, index: usize) {
        match (screen.page, index) {
            (Page::Create, 0) => screen.create_name.text.clear(),
            (Page::Create, 1) => screen.create_port.text.clear(),
            (Page::Create, 2) => screen.create_map.text.clear(),
            (Page::Join, 0) => screen.join_addr.text.clear(),
            (Page::Join, 1) => screen.join_port.text.clear(),
            (Page::Join, 2) => screen.join_token.text.clear(),
            (Page::Join, 3) => screen.join_name.text.clear(),
            _ => {}
        }
    }

    fn set_field(screen: &mut MultiplayerScreen, index: usize, text: &str) {
        clear_field(screen, index);
        screen.focus = index;
        for ch in text.chars() {
            screen.push_char(ch);
        }
    }

    #[test]
    fn navigation_reaches_both_pages_and_validates_the_fields() {
        let mut screen = MultiplayerScreen::new();
        screen.open("Player", 27015, "", "assets/maps/sala_prueba.json");
        assert!(screen.is_open());
        assert_eq!(screen.page(), Page::Choose);
        assert_eq!(screen.focus(), 0);

        // Enter on CREATE MATCH opens the Create page.
        screen.activate();
        assert_eq!(screen.page(), Page::Create);
        // Empty name / bad port / empty map are rejected with clear messages.
        set_field(&mut screen, 0, "");
        screen.focus = 3;
        screen.activate();
        assert_eq!(
            screen.state(),
            ConnectionState::Error(ConnectionError::InvalidName)
        );
        set_field(&mut screen, 0, "Ada");
        set_field(&mut screen, 1, "80");
        screen.focus = 3;
        screen.activate();
        assert_eq!(
            screen.state(),
            ConnectionState::Error(ConnectionError::InvalidPort)
        );
        screen.escape();
        assert_eq!(screen.page(), Page::Choose);

        // Join page fields: address, port, token, name; invalid token refused.
        screen.focus = 1;
        screen.activate();
        assert_eq!(screen.page(), Page::Join);
        assert_eq!(screen.page().field_count(), 4);
        set_field(&mut screen, 2, "not-a-token");
        screen.focus = 4;
        screen.activate();
        assert_eq!(
            screen.state(),
            ConnectionState::Error(ConnectionError::InvalidToken)
        );
        set_field(&mut screen, 0, "bad host name!!");
        screen.escape();
        assert_eq!(screen.page(), Page::Choose);
        assert!(screen.escape());
        assert!(!screen.is_open());
    }

    #[test]
    fn text_fields_filter_characters_and_backspace_removes_one_character() {
        let mut screen = MultiplayerScreen::new();
        screen.open("Player", 27015, "", "map");
        screen.activate(); // Create
                           // Port accepts digits only.
        set_field(&mut screen, 1, "27a0b15");
        assert_eq!(screen.field_value(1), "27015");
        screen.focus = 1;
        screen.backspace();
        assert_eq!(screen.field_value(1), "2701");

        screen.escape();
        screen.focus = 1;
        screen.activate(); // Join
                           // Token accepts hex only and is upper-cased.
        set_field(&mut screen, 2, "00ff11zz");
        assert_eq!(screen.field_value(2), "00FF11");
        // Spaces are refused in names.
        set_field(&mut screen, 3, "A B");
        assert_eq!(screen.field_value(3), "AB");
    }

    #[test]
    fn token_hex_round_trips_and_rejects_bad_input() {
        let token = Token::from_bytes([
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ]);
        let hex = token_to_hex(&token);
        assert_eq!(hex.as_str(), "00112233445566778899AABBCCDDEEFF");
        assert_eq!(parse_token(hex.as_str()), Some(token));
        assert_eq!(parse_token("00112233445566778899aabbccddeeff"), Some(token));
        assert_eq!(parse_token("0011"), None);
        assert_eq!(parse_token("00112233445566778899AABBCCDDEEGG"), None);
    }

    #[test]
    fn every_rejection_and_error_has_a_clear_message() {
        assert_eq!(
            error_for_status(ConnectionStatus::VersionIncompatible),
            ConnectionError::VersionIncompatible
        );
        assert_eq!(
            error_for_status(ConnectionStatus::TokenInvalid),
            ConnectionError::WrongToken
        );
        assert_eq!(
            error_for_status(ConnectionStatus::HostFull),
            ConnectionError::HostFull
        );
        assert_eq!(
            error_for_status(ConnectionStatus::InvalidName),
            ConnectionError::InvalidName
        );
        let errors = [
            ConnectionError::PortInUse(27015),
            ConnectionError::BindFailed,
            ConnectionError::InvalidPort,
            ConnectionError::InvalidName,
            ConnectionError::InvalidAddress,
            ConnectionError::InvalidToken,
            ConnectionError::InvalidMap,
            ConnectionError::TokenGeneration,
            ConnectionError::VersionIncompatible,
            ConnectionError::WrongToken,
            ConnectionError::HostFull,
            ConnectionError::Timeout,
            ConnectionError::HostClosed,
            ConnectionError::Transport,
        ];
        for error in errors {
            assert_ne!(error.message(), "");
        }
        assert_eq!(
            ConnectionError::WrongToken.message(),
            "Wrong session token."
        );
        assert_eq!(
            ConnectionError::HostFull.message(),
            "Session full; try again in a few seconds."
        );
        assert_eq!(
            ConnectionError::PortInUse(27015).message(),
            "Could not open that UDP port. Change the port."
        );
    }

    #[test]
    fn port_in_use_is_reported_before_any_socket_waits() {
        let mut first = MultiplayerScreen::new();
        first.open("Ada", 27015, "", "assets/maps/sala_prueba.json");
        first.activate();
        assert!(first.start_host(0), "ephemeral host binds");
        let port = first.host_endpoint().1;
        assert_ne!(port, 0);

        let mut second = MultiplayerScreen::new();
        second.open("Bob", 27015, "", "assets/maps/sala_prueba.json");
        second.activate();
        set_field(&mut second, 1, &port.to_string());
        second.focus = 3;
        second.activate();
        assert_eq!(
            second.state(),
            ConnectionState::Error(ConnectionError::PortInUse(port))
        );
    }

    #[test]
    fn loopback_host_and_client_connect_through_the_screen_and_hide_the_token() {
        let mut host = MultiplayerScreen::new();
        host.open("Host", 27015, "", "assets/maps/sala_prueba.json");
        host.activate();
        assert!(host.start_host(0));
        let port = host.host_endpoint().1;
        let token = host.token_hex().to_string();
        assert_eq!(token.len(), MP_TOKEN_HEX_LEN);
        assert_ne!(host.invite_code(), "");
        assert_eq!(host.state(), ConnectionState::Hosting { port });

        let mut client = MultiplayerScreen::new();
        client.open("Client", 27015, "127.0.0.1", "assets/maps/sala_prueba.json");
        // JOIN MATCH is the second button of the Choose page.
        client.focus = 1;
        client.activate();
        assert_eq!(client.page(), Page::Join);
        set_field(&mut client, 0, "127.0.0.1");
        set_field(&mut client, 1, &port.to_string());
        set_field(&mut client, 2, &token);
        set_field(&mut client, 3, "Client");
        client.focus = 4;
        client.activate();
        assert!(
            matches!(
                client.state(),
                ConnectionState::Connecting | ConnectionState::Connected { .. }
            ),
            "state after submit: {:?}",
            client.state()
        );

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            host.service();
            client.service();
            if matches!(host.state(), ConnectionState::Connected { .. })
                && matches!(client.state(), ConnectionState::Connected { .. })
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "no connection: host {:?}, client {:?}",
                host.state(),
                client.state()
            );
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(host.state(), ConnectionState::Connected { slot: HOST_SLOT });
        let ConnectionState::Connected { slot } = client.state() else {
            unreachable!();
        };
        assert!((1..=9).contains(&slot));

        // The token never lands in the host or client connection log.
        for log in [
            host.host.as_ref().expect("host alive").log(),
            client.client.as_ref().expect("client alive").log(),
        ] {
            for index in 0..log.len() {
                if let Some(line) = log.line(index) {
                    assert!(!line.contains(&token), "log leaked the token: {line}");
                }
            }
        }
    }

    #[test]
    fn wrong_token_shows_the_clear_wrong_session_token_error() {
        let mut host = MultiplayerScreen::new();
        host.open("Host", 27015, "", "assets/maps/sala_prueba.json");
        host.activate();
        assert!(host.start_host(0));
        let port = host.host_endpoint().1;

        let mut client = MultiplayerScreen::new();
        client.open("Client", 27015, "127.0.0.1", "assets/maps/sala_prueba.json");
        client.focus = 1;
        client.activate();
        set_field(&mut client, 0, "127.0.0.1");
        set_field(&mut client, 1, &port.to_string());
        set_field(&mut client, 2, "00000000000000000000000000000000");
        set_field(&mut client, 3, "Client");
        client.focus = 4;
        client.activate();

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            host.service();
            client.service();
            if matches!(client.state(), ConnectionState::Error(_)) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "no rejection: host {:?}, client {:?}",
                host.state(),
                client.state()
            );
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            client.state(),
            ConnectionState::Error(ConnectionError::WrongToken)
        );
        assert_eq!(
            client.state(),
            ConnectionState::Error(ConnectionError::WrongToken)
        );
        assert!(matches!(
            client.state(),
            ConnectionState::Error(err) if err.message() == "Wrong session token."
        ));
    }

    #[test]
    fn service_does_not_block_when_the_host_is_silent() {
        let mut screen = MultiplayerScreen::new();
        screen.open("Client", 27015, "127.0.0.1", "assets/maps/sala_prueba.json");
        screen.focus = 1;
        screen.activate();
        // A bound UDP socket that never answers the ENet connect.
        let blackhole = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)))
            .expect("bind blackhole");
        let port = blackhole.local_addr().expect("addr").port();
        set_field(&mut screen, 0, "127.0.0.1");
        set_field(&mut screen, 1, &port.to_string());
        set_field(&mut screen, 2, "00112233445566778899AABBCCDDEEFF");
        set_field(&mut screen, 3, "Client");
        screen.focus = 4;
        screen.activate();
        assert!(
            matches!(
                screen.state(),
                ConnectionState::Connecting | ConnectionState::Error(_)
            ),
            "state: {:?}",
            screen.state()
        );
        let started = Instant::now();
        for _ in 0..100 {
            screen.service();
        }
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "service blocked the frame: {:?}",
            started.elapsed()
        );
    }
}
