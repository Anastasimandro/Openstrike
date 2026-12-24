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

use super::theme::{self, bounds, contains, px};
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

/// Vertical distance from the window top to the first row, in pixels.
pub const MP_ROW_Y0: f32 = 88.0;

/// Height of one row, in pixels.
pub const MP_ROW_STEP: f32 = 30.0;

/// Width of the label column of a field, in pixels.
pub const MP_LABEL_WIDTH: f32 = 140.0;

/// Width of the PASTE and COPY buttons, in pixels.
pub const MP_CLIP_WIDTH: f32 = 72.0;

/// Longest tail of a field value that the text cache can draw.
pub const MP_VALUE_SHOWN: usize = 46;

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
            Self::Create => &["NAME", "PORT", "MAP"],
            Self::Join => &["ADDRESS", "PORT", "TOKEN", "NAME"],
        }
    }
}

/// What a left click asks the caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultiplayerClick {
    /// Nothing left to do.
    Handled,
    /// The screen closed.
    Closed,
    /// Paste the clipboard into the focused field.
    Paste,
    /// Put the session token on the clipboard.
    CopyToken,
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

/// Active session handed off from the menu to the match loop (`13e-1`).
// The session structs are moved once per match, never per frame; keeping them
// inline avoids boxing the socket owners during the hand-off.
#[allow(clippy::large_enum_variant)]
pub enum MatchHandoff {
    /// Host session accepted its first remote player.
    Host {
        /// Bound listening host.
        host: HostSession,
        /// Host player name shown in the menu.
        player_name: FixedStr<MP_NAME_MAX>,
        /// Map path typed in the Create page.
        map: FixedStr<MP_MAP_MAX>,
    },
    /// Client session accepted by the host.
    Client {
        /// Connected client session.
        client: ClientSession,
        /// Player slot assigned by the host.
        slot: u8,
        /// Map path opened by the menu.
        map: FixedStr<MP_MAP_MAX>,
    },
}

/// State of the multiplayer menu, including the active host or client session.
pub struct MultiplayerScreen {
    open: bool,
    page: Page,
    focus: usize,
    create_name: Input<MP_NAME_MAX>,
    create_port: Input<MP_PORT_MAX>,
    create_map: Input<MP_MAP_MAX>,
    join_map: Input<MP_MAP_MAX>,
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
    copied: bool,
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
            join_map: Input::new(),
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
            copied: false,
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
        self.join_map.set(map);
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

    /// Takes the accepted session out of the menu for the match loop.
    ///
    /// Returns `None` until the host has an accepted remote player or the
    /// client handshake is `Accepted`. The screen closes and clears the token
    /// display; the session socket is moved, never dropped.
    pub fn take_handoff(&mut self) -> Option<MatchHandoff> {
        if !self.open {
            return None;
        }
        let host_ready = self
            .host
            .as_ref()
            .is_some_and(|host| host.player_count() > 0);
        if host_ready {
            let host = self.host.take()?;
            let player_name = self.create_name.text;
            let map = self.create_map.text;
            self.close();
            return Some(MatchHandoff::Host {
                host,
                player_name,
                map,
            });
        }
        let slot = match self.client.as_ref().map(ClientSession::state) {
            Some(ClientState::Accepted { slot, .. }) => Some(slot),
            _ => None,
        };
        if let Some(slot) = slot {
            let client = self.client.take()?;
            let map = self.join_map.text;
            self.close();
            return Some(MatchHandoff::Client { client, slot, map });
        }
        None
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

    /// Focuses the field or button under the pointer.
    pub fn hover(&mut self, width: u32, height: u32, x: i32, y: i32) {
        if self.locked() {
            return;
        }
        if let Some(item) = (0..self.page.item_count())
            .find(|item| contains(self.item_quad(width, height, *item), x, y))
        {
            // Typing goes to the focused field, so only buttons follow a hover.
            if item >= self.page.field_count() {
                self.focus = item;
            }
        }
    }

    /// Handles a left click.
    pub fn click(&mut self, width: u32, height: u32, x: i32, y: i32) -> MultiplayerClick {
        if contains(theme::back_rect(width, height), x, y) {
            return if self.escape() {
                MultiplayerClick::Closed
            } else {
                MultiplayerClick::Handled
            };
        }
        if self.host.is_some() && contains(copy_rect(width, height), x, y) {
            return MultiplayerClick::CopyToken;
        }
        if self.locked() {
            return MultiplayerClick::Handled;
        }
        if let Some(field) = (0..self.page.field_count())
            .find(|field| contains(self.paste_quad(width, height, *field), x, y))
        {
            self.focus = field;
            return MultiplayerClick::Paste;
        }
        if let Some(item) = (0..self.page.item_count())
            .find(|item| contains(self.item_quad(width, height, *item), x, y))
        {
            self.focus = item;
            if item >= self.page.field_count() {
                self.activate();
            }
        }
        MultiplayerClick::Handled
    }

    /// Replaces the focused field with `text`, filtered like typed characters.
    /// Empty clipboard text leaves the field as it was.
    pub fn paste(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() || self.locked() || self.focus >= self.page.field_count() {
            return;
        }
        match (self.page, self.focus) {
            (Page::Create, 0) => self.create_name.text.clear(),
            (Page::Create, 1) => self.create_port.text.clear(),
            (Page::Create, 2) => self.create_map.text.clear(),
            (Page::Join, 0) => self.join_addr.text.clear(),
            (Page::Join, 1) => self.join_port.text.clear(),
            (Page::Join, 2) => self.join_token.text.clear(),
            (Page::Join, 3) => self.join_name.text.clear(),
            _ => {}
        }
        for ch in text.chars() {
            self.push_char(ch);
        }
    }

    /// Token to put on the clipboard; marks it as copied on screen.
    pub fn copy_token(&mut self) -> &str {
        self.copied = true;
        self.token_hex.as_str()
    }

    /// PASTE button at the right end of field `field`.
    fn paste_quad(&self, width: u32, height: u32, field: usize) -> Quad {
        let (x, y, w, h) = bounds(self.item_quad(width, height, field));
        rect_quad(x + w - MP_CLIP_WIDTH, y + 2.0, MP_CLIP_WIDTH - 2.0, h - 4.0)
    }

    /// Rectangle of the focusable item `item` of the current page.
    fn item_quad(&self, width: u32, height: u32, item: usize) -> Quad {
        let (left, top, w, _) = bounds(theme::window_rect(width, height));
        let x = left + theme::PADDING;
        let inner = w - theme::PADDING * 2.0;
        let fields = self.page.field_count();
        if self.page == Page::Choose {
            rect_quad(x, top + MP_ROW_Y0 + item as f32 * 92.0, inner, 80.0)
        } else if item < fields {
            rect_quad(
                x,
                top + MP_ROW_Y0 + item as f32 * MP_ROW_STEP,
                inner,
                MP_ROW_STEP - 2.0,
            )
        } else {
            rect_quad(
                x + MP_LABEL_WIDTH,
                top + MP_ROW_Y0 + fields as f32 * MP_ROW_STEP + 10.0,
                240.0,
                36.0,
            )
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
                self.copied = false;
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

    /// Draws the window after the menu scene. Returns the draw calls added.
    pub fn draw(&self, renderer: &mut Renderer) -> u32 {
        let (width, height) = renderer.size();
        let before = renderer.draw_calls();
        {
            let shapes = renderer.begin_2d();
            theme::window_shapes(shapes, width, height);
            for item in 0..self.page.item_count() {
                let (x, y, w, h) = bounds(self.item_quad(width, height, item));
                let focused = self.focus == item && !self.locked();
                let field = item < self.page.field_count();
                let fill = if focused {
                    theme::SURFACE_FOCUS
                } else {
                    theme::SURFACE
                };
                shapes.rect(x, y, w, h, fill);
                if focused {
                    shapes.rect(x, y, 3.0, h, theme::ACCENT);
                }
                if field && !self.locked() {
                    let (left, top, w, h) = bounds(self.paste_quad(width, height, item));
                    shapes.rect(left, top, w, h, theme::BG_BAR);
                    shapes.border(left, top, w, h, 1.0, theme::LINE);
                }
                if !field {
                    let color = if focused { theme::ACCENT } else { theme::LINE };
                    shapes.border(x, y, w, h, 1.0, color);
                }
            }
        }
        renderer.end_2d();

        theme::window_text(
            renderer,
            self.title(),
            "Tab select  -  Enter confirm  -  Esc back",
        );
        self.draw_body(renderer);
        renderer.draw_calls().saturating_sub(before)
    }

    fn title(&self) -> &'static str {
        match self.page {
            Page::Choose => "MULTIPLAYER",
            Page::Create => "CREATE MATCH",
            Page::Join => "JOIN MATCH",
        }
    }

    #[allow(clippy::too_many_lines)] // one linear pass over the page
    fn draw_body(&self, renderer: &mut Renderer) {
        let (width, height) = renderer.size();
        let (left, top, _, _) = bounds(theme::window_rect(width, height));
        let text_x = px(left + theme::PADDING);
        let row_y = |row: usize| px(top + MP_ROW_Y0 + row as f32 * MP_ROW_STEP);
        let mut line = FixedStr::<MP_LINE_MAX>::new();

        if self.page == Page::Choose {
            let cards = [
                ("CREATE MATCH", "Host on this computer and share the token"),
                ("JOIN MATCH", "Connect to a host with its IP and token"),
            ];
            for (item, (name, about)) in cards.iter().enumerate() {
                let (x, y, _, _) = bounds(self.item_quad(width, height, item));
                let _ = renderer.draw_text(name, px(x + 20.0), px(y + 16.0), theme::TEXT);
                let _ = renderer.draw_text(about, px(x + 20.0), px(y + 46.0), theme::DIM);
            }
            let _ = renderer.draw_text(
                "No server list: LAN, Radmin or direct IP",
                text_x,
                row_y(8),
                theme::DIM,
            );
            return;
        }

        for (index, label) in self.page.field_labels().iter().enumerate() {
            let (x, y, _, _) = bounds(self.item_quad(width, height, index));
            let focused = self.focus == index && !self.locked();
            let color = if focused { theme::TEXT } else { theme::DIM };
            let _ = renderer.draw_text(label, px(x + 12.0), px(y + 2.0), theme::ACCENT);
            let value = self.field_value(index);
            let mut start = value.len().saturating_sub(MP_VALUE_SHOWN);
            while !value.is_char_boundary(start) {
                start += 1;
            }
            line.clear();
            let _ = line.push_str(&value[start..]);
            if focused {
                let _ = line.push_char('_');
            }
            if !line.as_str().is_empty() {
                let _ =
                    renderer.draw_text(line.as_str(), px(x + MP_LABEL_WIDTH), px(y + 2.0), color);
            }
            if !self.locked() {
                let paste = self.paste_quad(width, height, index);
                theme::centered(renderer, paste, "PASTE", theme::TEXT);
            }
        }
        let button = self.item_quad(width, height, self.page.field_count());
        theme::centered(renderer, button, self.page.button_label(), theme::TEXT);
        self.draw_status_line(renderer, text_x, row_y(7), &mut line);

        if self.page == Page::Join {
            let hint = match self.state {
                ConnectionState::Error(_) => "Fix the field and press Enter to retry",
                ConnectionState::Idle => "Enter the host address, port and token",
                _ => "Connecting does not block the game",
            };
            let _ = renderer.draw_text(hint, text_x, row_y(8), theme::DIM);
            let _ = renderer.draw_text(
                "No encryption: traffic is visible",
                text_x,
                row_y(12),
                theme::DIM,
            );
            return;
        }

        let Some(host) = self.host.as_ref() else {
            let _ = renderer.draw_text(
                "Share the port and token; no encryption",
                text_x,
                row_y(8),
                theme::DIM,
            );
            return;
        };
        line.clear();
        let _ = line.push_str("IP ");
        let _ = line.push_str(self.host_ip.as_str());
        let _ = line.push_str("   PORT ");
        push_u32(&mut line, u32::from(self.host_port));
        let _ = renderer.draw_text(line.as_str(), text_x, row_y(8), theme::TEXT);

        line.clear();
        let _ = line.push_str("TOKEN  ");
        let _ = line.push_str(self.token_hex.as_str());
        let _ = renderer.draw_text(line.as_str(), text_x, row_y(9), theme::TEXT);

        let label = if self.copied { "COPIED" } else { "COPY" };
        theme::centered(renderer, copy_rect(width, height), label, theme::TEXT);

        line.clear();
        let _ = line.push_str("INVITE  ");
        let _ = line.push_str(self.invite_code.as_str());
        let _ = line.push_str("  (not a password)");
        let _ = renderer.draw_text(line.as_str(), text_x, row_y(10), theme::DIM);

        if let Some(player) = (1..=9).find_map(|slot| host.remote_player(slot)) {
            line.clear();
            let _ = line.push_str("Player ");
            let _ = line.push_str(player.name.as_str());
            let _ = line.push_str(" joined");
            let _ = renderer.draw_text(line.as_str(), text_x, row_y(11), theme::OK);
        }
        let _ = renderer.draw_text(
            "Share these privately. No encryption.",
            text_x,
            row_y(12),
            theme::DIM,
        );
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
            ConnectionState::Idle => theme::DIM,
            ConnectionState::Hosting { port } => {
                let _ = line.push_str("Waiting for a player on port ");
                push_u32(line, u32::from(port));
                theme::DIM
            }
            ConnectionState::Connecting => {
                let _ = line.push_str("Connecting...");
                theme::DIM
            }
            ConnectionState::Connected { slot } => {
                if slot == HOST_SLOT && self.host.is_some() {
                    let _ = line.push_str("Connected: a player joined the match");
                } else {
                    let _ = line.push_str("Connected in slot ");
                    push_u32(line, u32::from(slot));
                }
                theme::OK
            }
            ConnectionState::Error(error) => {
                let _ = line.push_str(error.message());
                theme::ERROR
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

/// COPY button on the token line of a hosted session.
fn copy_rect(width: u32, height: u32) -> Quad {
    let (x, y, w, _) = bounds(theme::window_rect(width, height));
    rect_quad(
        x + w - theme::PADDING - MP_CLIP_WIDTH,
        y + MP_ROW_Y0 + 9.0 * MP_ROW_STEP - 4.0,
        MP_CLIP_WIDTH,
        28.0,
    )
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

#[cfg(test)]
mod tests {
    use std::net::{SocketAddr, SocketAddrV4};
    use std::thread;
    use std::time::Duration;

    use openstrike_core::map::Map;
    use openstrike_net::match_loop::{default_client_spawn, ClientMatch, HostMatch};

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
    fn paste_replaces_the_focused_field_and_filters_it() {
        let mut screen = MultiplayerScreen::new();
        screen.open("Player", 27015, "", "map");
        screen.focus = 1;
        screen.activate(); // Join
        screen.focus = 2;
        screen.paste("  00112233445566778899aabbccddeeff\n");
        assert_eq!(screen.field_value(2), "00112233445566778899AABBCCDDEEFF");
        screen.paste("");
        assert_eq!(screen.field_value(2).len(), MP_TOKEN_HEX_LEN);
        screen.focus = 0;
        screen.paste("192.168.1.20");
        assert_eq!(screen.field_value(0), "192.168.1.20");
    }

    #[test]
    fn every_error_message_fits_the_text_cache() {
        // Longer lines are silently not drawn by the text module.
        for error in [
            ConnectionError::PortInUse(1),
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
        ] {
            assert!(error.message().len() <= 48, "{}", error.message());
        }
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
    fn accepted_sessions_hand_off_to_the_match_loop_and_clear_the_token() {
        let map_path = "assets/maps/sala_prueba.json";
        let mut host = MultiplayerScreen::new();
        host.open("Host", 27015, "", map_path);
        host.activate();
        assert!(host.start_host(0));
        let port = host.host_endpoint().1;
        let token = host.token_hex().to_string();

        let mut client = MultiplayerScreen::new();
        client.open("Client", 27015, "127.0.0.1", map_path);
        client.focus = 1;
        client.activate();
        set_field(&mut client, 0, "127.0.0.1");
        set_field(&mut client, 1, &port.to_string());
        set_field(&mut client, 2, &token);
        set_field(&mut client, 3, "Client");
        client.focus = 4;
        client.activate();

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            host.service();
            client.service();
            if host.take_handoff_ready() && client.take_handoff_ready() {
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
        let host_handoff = host.take_handoff().expect("host handoff");
        assert!(!host.is_open());
        assert_eq!(host.token_hex(), "");
        let client_handoff = client.take_handoff().expect("client handoff");
        assert!(!client.is_open());
        assert_eq!(client.token_hex(), "");

        let map = Map::from_json_bytes(include_bytes!("../../../../assets/maps/sala_prueba.json"))
            .expect("the test room must load");
        match host_handoff {
            MatchHandoff::Host {
                host: session,
                player_name,
                map: handoff_map,
            } => {
                assert_eq!(player_name.as_str(), "Host");
                assert_eq!(handoff_map.as_str(), map_path);
                let host_match =
                    HostMatch::from_host(session, &map, player_name.as_str()).expect("host match");
                assert_eq!(host_match.player_count(), 2);
                assert!(host_match.player(0).is_some());
                assert!(host_match.player(1).is_some());
            }
            MatchHandoff::Client { .. } => panic!("expected the host handoff"),
        }
        match client_handoff {
            MatchHandoff::Client {
                client: session,
                slot,
                map: handoff_map,
            } => {
                assert_eq!(handoff_map.as_str(), map_path);
                let client_match = ClientMatch::from_session(session, default_client_spawn(&map));
                assert_eq!(client_match.slot(), Some(slot));
                assert!(matches!(client_match.state(), ClientState::Accepted { .. }));
            }
            MatchHandoff::Host { .. } => panic!("expected the client handoff"),
        }
    }

    /// Test helper: whether [`MultiplayerScreen::take_handoff`] has a session.
    impl MultiplayerScreen {
        fn take_handoff_ready(&self) -> bool {
            match (&self.state, self.host.as_ref(), self.client.as_ref()) {
                (ConnectionState::Connected { .. }, Some(host), _) => host.player_count() > 0,
                (ConnectionState::Connected { .. }, _, Some(client)) => {
                    matches!(client.state(), ClientState::Accepted { .. })
                }
                _ => false,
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
