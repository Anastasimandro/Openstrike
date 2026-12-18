// Copyright (c) 2026 OpenStrike Project
// protocol.rs is part of OpenStrike.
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

//! The `PKT_CONEXION` codec (`13a-2`).
//!
//! Every field is encoded by hand in little-endian order through [`Writer`]
//! and decoded through the bounds-checked [`Reader`]
//! (`04_REFERENCIA_C99.md` §10). No cast reads a struct from the wire and no
//! path of a decoder can panic on arbitrary bytes.
//!
//! Request (`multiplayer/02_TRANSPORTE_ENET.md` §5.4, fixed in `13a-2`):
//! 1 B type + 2 B protocol version + 16 B token + 1 B requested slot +
//! 32 B name (31 bytes + NUL) = **52 B**.
//!
//! Reply (fixed in `13a-2`, see `multiplayer/05_CONEXION_NAT_RECONEXION.md`):
//! 1 B type + 1 B status + 1 B assigned slot = **3 B**.

use core::fmt;
use core::str;

use crate::fixed::FixedStr;

pub use crate::net::wire::{Reader, WireError, Writer};

/// Protocol version carried by `PKT_CONEXION` (fixed in `13a-2`).
pub const PROTOCOL_VERSION: u16 = 1;

/// Packet type of `PKT_SNAPSHOT` (`06_REFERENCIA_GAME.md`).
pub const PKT_SNAPSHOT: u8 = 0x01;
/// Packet type of `PKT_INPUT` (`06_REFERENCIA_GAME.md`).
pub const PKT_INPUT: u8 = 0x02;
/// Packet type of `PKT_EVENTO_RONDA` (`06_REFERENCIA_GAME.md`).
pub const PKT_EVENTO_RONDA: u8 = 0x03;
/// Packet type of `PKT_CHAT` (`06_REFERENCIA_GAME.md`, reserved in v1).
pub const PKT_CHAT: u8 = 0x04;
/// Packet type of `PKT_CONEXION` (`06_REFERENCIA_GAME.md`).
pub const PKT_CONEXION: u8 = 0x05;
/// Packet type of `PKT_DESCONEXION` (`06_REFERENCIA_GAME.md`).
pub const PKT_DESCONEXION: u8 = 0x06;
/// Packet type of `PKT_EVENTO`, the additive extension (`D-17`).
pub const PKT_EVENTO: u8 = 0x07;

/// Channel 0: reliable, ordered (handshake, events, rounds, chat).
pub const CHANNEL_EVENTS: u8 = 0;
/// Channel 1: unreliable sequenced (`PKT_INPUT` and `PKT_SNAPSHOT`).
pub const CHANNEL_REALTIME: u8 = 1;

/// Wire length of the `PKT_SNAPSHOT` feedback header
/// (`multiplayer/04_SNAPSHOTS_PREDICCION.md` §2).
pub const SNAPSHOT_HEADER_LEN: usize = 15;
/// Minimum wire length of `PKT_SNAPSHOT`: the 15 B header
/// (`multiplayer/02_TRANSPORTE_ENET.md` §5.2).
pub const SNAPSHOT_MIN_LEN: usize = SNAPSHOT_HEADER_LEN;
/// Serialized size of one player state in `PKT_SNAPSHOT` (D-15).
pub const SNAPSHOT_PLAYER_LEN: usize = 31;
/// Maximum number of player states in one snapshot (10 player slots).
pub const SNAPSHOT_MAX_PLAYERS: usize = 10;
/// Largest `PKT_SNAPSHOT` application payload: 15 + 10 × 31 = 325 B.
pub const SNAPSHOT_MAX_LEN: usize =
    SNAPSHOT_HEADER_LEN + SNAPSHOT_MAX_PLAYERS * SNAPSHOT_PLAYER_LEN;
/// `flags` bit 0 of a snapshot player state: crouched.
pub const SNAPSHOT_FLAG_CROUCHED: u8 = 1 << 0;
/// `flags` bit 1: on ground.
pub const SNAPSHOT_FLAG_ON_GROUND: u8 = 1 << 1;
/// `flags` bit 2: walking.
pub const SNAPSHOT_FLAG_WALKING: u8 = 1 << 2;
/// `flags` bit 3: shooting.
pub const SNAPSHOT_FLAG_SHOOTING: u8 = 1 << 3;
/// Reserved bits 4–7 of the snapshot `flags`; a decoder rejects them set.
pub const SNAPSHOT_FLAG_RESERVED_MASK: u8 = 0b1111_0000;
/// Highest valid `hp` of a snapshot player state (`multiplayer/04` §3).
pub const SNAPSHOT_MAX_HP: u8 = 100;
/// Size of `InputCmd` on the wire in bytes (`multiplayer/03_INPUT_Y_EVENTOS.md`
/// §2).
pub const INPUT_CMD_LEN: usize = 17;
/// Exact wire length of `PKT_INPUT`: 1 B type + 17 B `InputCmd`.
pub const INPUT_PACKET_LEN: usize = 18;

/// `saltar_held` (jump), bit 0 of `InputCmd::flags`.
pub const INPUT_FLAG_JUMP: u8 = 1 << 0;
/// `agachar_held` (crouch), bit 1 of `InputCmd::flags`.
pub const INPUT_FLAG_CROUCH: u8 = 1 << 1;
/// `caminar_held` (walk), bit 2 of `InputCmd::flags`.
pub const INPUT_FLAG_WALK: u8 = 1 << 2;
/// `disparar_held` (fire), bit 3 of `InputCmd::flags`.
pub const INPUT_FLAG_FIRE: u8 = 1 << 3;
/// `recargar_pressed` (reload edge), bit 4 of `InputCmd::flags`.
pub const INPUT_FLAG_RELOAD: u8 = 1 << 4;
/// `usar_pressed` (use edge), bit 5 of `InputCmd::flags`.
pub const INPUT_FLAG_USE: u8 = 1 << 5;
/// Reserved bits 6 and 7 of `InputCmd::flags`; must be 0.
pub const INPUT_FLAG_RESERVED_MASK: u8 = 0b1100_0000;
/// Send rate of `PKT_INPUT` in hertz (`06_REFERENCIA_GAME.md`: 30 Hz).
pub const INPUT_RATE_HZ: u32 = 30;
/// Scale of `yaw` and `pitch` on the wire: degrees ×100
/// (`06_REFERENCIA_GAME.md`).
pub const INPUT_ANGLE_SCALE: f32 = 100.0;
/// Wire length of the `PKT_EVENTO` header: 1 B type + 2 B `seq` +
/// 4 B `tick_cliente` + 1 B `evento` = 8 bytes
/// (`multiplayer/03_INPUT_Y_EVENTOS.md` §6).
pub const EVENT_HEADER_LEN: usize = 8;
/// Minimum wire length of `PKT_EVENTO`: the 8 B header (`03_INPUT_Y_EVENTOS.md` §6).
pub const EVENT_MIN_LEN: usize = EVENT_HEADER_LEN;
/// `evento` value of `DISPARO` (fire): `u8 weapon` + `u8 mode`.
pub const EVENT_FIRE: u8 = 1;
/// `evento` value of `RECARGA` (reload): no payload.
pub const EVENT_RELOAD: u8 = 2;
/// `evento` value of `CAMBIO_ARMA` (switch): `u8 slot`.
pub const EVENT_SWITCH: u8 = 3;
/// `evento` value of `GRANADA` (grenade): `u8 type` + `i16 yaw` + `i16 pitch`.
pub const EVENT_GRENADE: u8 = 4;
/// `evento` value of `PLANTA` (plant): no payload.
pub const EVENT_PLANT: u8 = 5;
/// `evento` value of `DEFUSE`: `u8 start`.
pub const EVENT_DEFUSE: u8 = 6;
/// `evento` value of `COMPRA` (buy): `u8 item` + `u8 quantity`.
pub const EVENT_BUY: u8 = 7;
/// `evento` value of `RADIO`: `u8 message`.
pub const EVENT_RADIO: u8 = 8;
/// Payload length of `DISPARO`: 2 bytes.
pub const EVENT_FIRE_LEN: usize = 2;
/// Payload length of `RECARGA`: 0 bytes.
pub const EVENT_RELOAD_LEN: usize = 0;
/// Payload length of `CAMBIO_ARMA`: 1 byte.
pub const EVENT_SWITCH_LEN: usize = 1;
/// Payload length of `GRANADA`: 5 bytes.
pub const EVENT_GRENADE_LEN: usize = 5;
/// Payload length of `PLANTA`: 0 bytes.
pub const EVENT_PLANT_LEN: usize = 0;
/// Payload length of `DEFUSE`: 1 byte.
pub const EVENT_DEFUSE_LEN: usize = 1;
/// Payload length of `COMPRA`: 2 bytes.
pub const EVENT_BUY_LEN: usize = 2;
/// Payload length of `RADIO`: 1 byte.
pub const EVENT_RADIO_LEN: usize = 1;
/// Largest `PKT_EVENTO` packet: 8 B header + 5 B `GRANADA` payload = 13 bytes.
pub const EVENT_MAX_LEN: usize = EVENT_HEADER_LEN + EVENT_GRENADE_LEN;
/// Channel of `PKT_EVENTO`: channel 0, reliable ordered (`multiplayer/03` §6).
pub const EVENT_CHANNEL: u8 = CHANNEL_EVENTS;

/// Length of the session token in bytes (128 bits, `D-19`).
pub const TOKEN_LEN: usize = 16;

/// Size of the name field on the wire, including the zero terminator.
pub const NAME_WIRE_LEN: usize = 32;

/// Longest valid player name in bytes (31 bytes plus the terminator).
pub const NAME_MAX_LEN: usize = NAME_WIRE_LEN - 1;

/// Wire size of the `PKT_CONEXION` request: 1 + 2 + 16 + 1 + 32 = 52 bytes.
pub const CONNECTION_REQUEST_SIZE: usize = 52;

/// Wire size of the `PKT_CONEXION` reply: 1 + 1 + 1 = 3 bytes.
pub const CONNECTION_REPLY_SIZE: usize = 3;

/// Byte offset of the packet type in the request.
pub const OFFSET_TYPE: usize = 0;
/// Byte offset of `version_protocolo` in the request.
pub const OFFSET_VERSION: usize = 1;
/// Byte offset of the token in the request.
pub const OFFSET_TOKEN: usize = 3;
/// Byte offset of `slot_solicitado` in the request.
pub const OFFSET_SLOT: usize = 19;
/// Byte offset of `nombre` in the request.
pub const OFFSET_NAME: usize = 20;
/// Byte offset of the status in the reply.
pub const OFFSET_REPLY_STATUS: usize = 1;
/// Byte offset of the assigned slot in the reply.
pub const OFFSET_REPLY_SLOT: usize = 2;

/// Every packet type of `06` plus the additive `PKT_EVENTO` (`D-17`).
///
/// `multiplayer/02_TRANSPORTE_ENET.md` §4 fixes the byte value, the channel
/// and the minimum length of each type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketType {
    /// `PKT_SNAPSHOT` 0x01, channel 1.
    Snapshot = PKT_SNAPSHOT,
    /// `PKT_INPUT` 0x02, channel 1.
    Input = PKT_INPUT,
    /// `PKT_EVENTO_RONDA` 0x03, channel 0.
    RoundEvent = PKT_EVENTO_RONDA,
    /// `PKT_CHAT` 0x04, channel 0 (reserved in v1).
    Chat = PKT_CHAT,
    /// `PKT_CONEXION` 0x05, channel 0.
    Connection = PKT_CONEXION,
    /// `PKT_DESCONEXION` 0x06, channel 0.
    Disconnect = PKT_DESCONEXION,
    /// `PKT_EVENTO` 0x07, channel 0 (extension of this guide).
    Event = PKT_EVENTO,
}

impl PacketType {
    /// The wire byte of this type.
    #[inline]
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Channel of this type: 0 for events, 1 for input and snapshots.
    #[inline]
    #[must_use]
    pub const fn channel(self) -> u8 {
        match self {
            Self::Snapshot | Self::Input => CHANNEL_REALTIME,
            Self::RoundEvent | Self::Chat | Self::Connection | Self::Disconnect | Self::Event => {
                CHANNEL_EVENTS
            }
        }
    }

    /// `true` for the real-time types of channel 1 (input and snapshot).
    #[inline]
    #[must_use]
    pub const fn is_realtime(self) -> bool {
        self.channel() == CHANNEL_REALTIME
    }

    /// Minimum wire length in bytes, including the leading type byte.
    ///
    /// The types whose layout is not fixed yet (`PKT_EVENTO_RONDA`,
    /// `PKT_CHAT`, `PKT_DESCONEXION`) require at least the type byte.
    #[inline]
    #[must_use]
    pub const fn minimum_len(self) -> usize {
        match self {
            Self::Snapshot => SNAPSHOT_MIN_LEN,
            Self::Input => INPUT_PACKET_LEN,
            Self::Connection => CONNECTION_REPLY_SIZE,
            Self::Event => EVENT_MIN_LEN,
            Self::RoundEvent | Self::Chat | Self::Disconnect => 1,
        }
    }
}

impl TryFrom<u8> for PacketType {
    type Error = WireError;

    /// Parses a wire byte; an unknown value is [`WireError::InvalidType`].
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            PKT_SNAPSHOT => Ok(Self::Snapshot),
            PKT_INPUT => Ok(Self::Input),
            PKT_EVENTO_RONDA => Ok(Self::RoundEvent),
            PKT_CHAT => Ok(Self::Chat),
            PKT_CONEXION => Ok(Self::Connection),
            PKT_DESCONEXION => Ok(Self::Disconnect),
            PKT_EVENTO => Ok(Self::Event),
            _ => Err(WireError::InvalidType),
        }
    }
}

/// A 128-bit session token (`D-19`).
///
/// The token is compared in constant time and its [`fmt::Debug`] output is
/// always `Token(..)`, so it cannot leak into a log by accident.
#[derive(Clone, Copy, Eq)]
pub struct Token([u8; TOKEN_LEN]);

impl Token {
    /// Wraps 16 raw bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; TOKEN_LEN]) -> Self {
        Self(bytes)
    }

    /// The 16 raw bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; TOKEN_LEN] {
        &self.0
    }

    /// Compares two tokens without an early exit.
    #[must_use]
    pub fn constant_time_eq(self, other: Self) -> bool {
        let mut diff = 0_u8;
        for (left, right) in self.0.iter().zip(other.0.iter()) {
            diff |= left ^ right;
        }
        diff == 0
    }
}

impl PartialEq for Token {
    fn eq(&self, other: &Self) -> bool {
        self.constant_time_eq(*other)
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(..)")
    }
}

/// Outcome byte of the `PKT_CONEXION` reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ConnectionStatus {
    /// The host accepted the client and assigned it a slot.
    Accepted = 0,
    /// The protocol version does not match.
    VersionIncompatible = 1,
    /// The token does not match the session token.
    TokenInvalid = 2,
    /// All remote player slots are taken; the client may retry.
    HostFull = 3,
    /// The player name was rejected.
    InvalidName = 4,
    /// The host did not answer in time, or the pending handshake expired.
    Timeout = 5,
}

impl ConnectionStatus {
    /// The wire value of this status.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Parses a wire value; an unknown byte is `None`.
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Accepted),
            1 => Some(Self::VersionIncompatible),
            2 => Some(Self::TokenInvalid),
            3 => Some(Self::HostFull),
            4 => Some(Self::InvalidName),
            5 => Some(Self::Timeout),
            _ => None,
        }
    }

    /// `true` only for [`ConnectionStatus::Accepted`].
    #[inline]
    #[must_use]
    pub const fn is_accepted(self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// Client request to join a session (`PKT_CONEXION`, 52 B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectionRequest {
    /// Protocol version of the sender.
    pub version: u16,
    /// Session token of the host.
    pub token: Token,
    /// Slot the client would like to have (the host decides).
    pub requested_slot: u8,
    /// Player name, at most 31 bytes.
    pub name: FixedStr<NAME_MAX_LEN>,
}

impl ConnectionRequest {
    /// Wire size of the request in bytes.
    pub const WIRE_SIZE: usize = CONNECTION_REQUEST_SIZE;

    /// Builds a request, validating and truncating the name.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::InvalidName`] when `name` is empty or contains a
    /// control character. A name longer than 31 bytes is truncated on a
    /// character boundary.
    pub fn new(
        version: u16,
        token: Token,
        requested_slot: u8,
        name: &str,
    ) -> Result<Self, WireError> {
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(WireError::InvalidName);
        }
        Ok(Self {
            version,
            token,
            requested_slot,
            name: FixedStr::from_text(name),
        })
    }

    /// Encodes the request into `out` and returns the number of bytes written.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when `out` is shorter than 52 bytes.
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, WireError> {
        let mut writer = Writer::new(out);
        writer.u8(PKT_CONEXION)?;
        writer.u16(self.version)?;
        writer.bytes(self.token.as_bytes())?;
        writer.u8(self.requested_slot)?;
        let mut name = [0_u8; NAME_WIRE_LEN];
        let text = self.name.as_str().as_bytes();
        if let Some(dst) = name.get_mut(..text.len()) {
            dst.copy_from_slice(text);
        }
        writer.bytes(&name)?;
        Ok(writer.written())
    }

    /// Decodes a request from a received buffer.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] on a short buffer,
    /// [`WireError::InvalidType`] on another packet type,
    /// [`WireError::InvalidName`] on a bad name and
    /// [`WireError::TrailingBytes`] when extra bytes follow the packet.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(bytes);
        let packet_type = reader.u8()?;
        if packet_type != PKT_CONEXION {
            return Err(WireError::InvalidType);
        }
        let version = reader.u16()?;
        let raw_token = reader.bytes(TOKEN_LEN)?;
        let mut token = [0_u8; TOKEN_LEN];
        token.copy_from_slice(raw_token);
        let requested_slot = reader.u8()?;
        let raw_name = reader.bytes(NAME_WIRE_LEN)?;
        let name = decode_name(raw_name)?;
        reader.finish()?;
        Ok(Self {
            version,
            token: Token::from_bytes(token),
            requested_slot,
            name,
        })
    }
}

/// Host answer to a [`ConnectionRequest`] (3 B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectionReply {
    /// Accepted or the rejection reason.
    pub status: ConnectionStatus,
    /// Player slot assigned on acceptance; 0 otherwise.
    pub assigned_slot: u8,
}

impl ConnectionReply {
    /// Wire size of the reply in bytes.
    pub const WIRE_SIZE: usize = CONNECTION_REPLY_SIZE;

    /// Builds a reply.
    #[must_use]
    pub const fn new(status: ConnectionStatus, assigned_slot: u8) -> Self {
        Self {
            status,
            assigned_slot,
        }
    }

    /// Encodes the reply into `out` and returns the number of bytes written.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when `out` is shorter than 3 bytes.
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, WireError> {
        let mut writer = Writer::new(out);
        writer.u8(PKT_CONEXION)?;
        writer.u8(self.status.as_u8())?;
        writer.u8(self.assigned_slot)?;
        Ok(writer.written())
    }

    /// Decodes a reply from a received buffer.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] on a short buffer,
    /// [`WireError::InvalidType`] on another packet type,
    /// [`WireError::UnknownStatus`] on an unknown status byte and
    /// [`WireError::TrailingBytes`] when extra bytes follow the packet.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(bytes);
        let packet_type = reader.u8()?;
        if packet_type != PKT_CONEXION {
            return Err(WireError::InvalidType);
        }
        let status = ConnectionStatus::from_u8(reader.u8()?).ok_or(WireError::UnknownStatus)?;
        let assigned_slot = reader.u8()?;
        reader.finish()?;
        Ok(Self {
            status,
            assigned_slot,
        })
    }
}

/// Encodes a yaw angle in degrees as the `i16` ×100 of `InputCmd`.
///
/// The angle wraps into [-180, 180) so every direction fits in `i16`; a
/// non-finite value becomes 0.
#[inline]
#[must_use]
// Do not fuse the multiply-add: FMA rounds differently between targets and
// the wire encoding must be bit-identical (`12_TRAMPAS_CONOCIDAS` §4).
#[allow(clippy::suboptimal_flops)]
pub fn encode_yaw_x100(degrees: f32) -> i16 {
    if !degrees.is_finite() {
        return 0;
    }
    let turns = libm::floorf((degrees + 180.0) / 360.0);
    let wrapped = degrees - 360.0 * turns;
    encode_scaled_x100(wrapped)
}

/// Encodes a pitch angle in degrees as the `i16` ×100 of `InputCmd`.
///
/// The value is clamped to the `i16` range; a non-finite value becomes 0.
#[inline]
#[must_use]
pub fn encode_pitch_x100(degrees: f32) -> i16 {
    if !degrees.is_finite() {
        return 0;
    }
    encode_scaled_x100(degrees)
}

#[inline]
fn encode_scaled_x100(degrees: f32) -> i16 {
    let scaled = libm::roundf(degrees * INPUT_ANGLE_SCALE);
    if scaled >= f32::from(i16::MAX) {
        i16::MAX
    } else if scaled <= f32::from(i16::MIN) {
        i16::MIN
    } else {
        // Bounds checked above: the value fits in `i16` and `roundf` left no
        // fraction.
        #[allow(clippy::cast_possible_truncation)]
        let value = scaled as i16;
        value
    }
}

/// Why an `InputCmd` was refused by [`InputCmd::validate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    /// `wish_x` or `wish_z` is NaN or infinite.
    NonFinite,
    /// The wish direction has length greater than 1.
    WishTooLong,
    /// A reserved bit (6 or 7) of `flags` is set.
    ReservedBits,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("wish direction is not finite"),
            Self::WishTooLong => f.write_str("wish direction is longer than 1"),
            Self::ReservedBits => f.write_str("reserved input flag bits are set"),
        }
    }
}

impl std::error::Error for InputError {}

/// Continuous client input of one tick (`InputCmd`, 17 B at 30 Hz).
///
/// Layout of `multiplayer/03_INPUT_Y_EVENTOS.md` §2: 4 B tick, 4 B `wish_x`,
/// 4 B `wish_z`, 2 B yaw ×100, 2 B pitch ×100, 1 B flags. The packet adds the
/// 1 B `PKT_INPUT` type in front (18 B total, channel 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputCmd {
    /// Client simulation tick.
    pub tick: u32,
    /// Movement direction on X (-1..1).
    pub wish_x: f32,
    /// Movement direction on Z (-1..1).
    pub wish_z: f32,
    /// Yaw in degrees ×100.
    pub yaw: i16,
    /// Pitch in degrees ×100.
    pub pitch: i16,
    /// Held and edge buttons (`INPUT_FLAG_*`).
    pub flags: u8,
}

impl InputCmd {
    /// Wire size of `InputCmd` without the type byte: 17 bytes.
    pub const WIRE_SIZE: usize = INPUT_CMD_LEN;
    /// Wire size of the `PKT_INPUT` packet: 1 + 17 = 18 bytes.
    pub const PACKET_SIZE: usize = INPUT_PACKET_LEN;

    /// A neutral command: no movement and no buttons.
    #[inline]
    #[must_use]
    pub const fn zero(tick: u32) -> Self {
        Self {
            tick,
            wish_x: 0.0,
            wish_z: 0.0,
            yaw: 0,
            pitch: 0,
            flags: 0,
        }
    }

    /// Validates the host rules of `03_INPUT_Y_EVENTOS.md` §5: finite wish
    /// of length ≤ 1 and reserved flag bits at 0.
    ///
    /// # Errors
    ///
    /// Returns [`InputError::NonFinite`], [`InputError::WishTooLong`] or
    /// [`InputError::ReservedBits`].
    pub fn validate(&self) -> Result<(), InputError> {
        if !self.wish_x.is_finite() || !self.wish_z.is_finite() {
            return Err(InputError::NonFinite);
        }
        // Do not fuse the multiply-add: FMA rounds differently between
        // targets and the validation must be bit-identical (`12_TRAMPAS` §4).
        #[allow(clippy::suboptimal_flops)]
        let length_squared = self.wish_x * self.wish_x + self.wish_z * self.wish_z;
        if length_squared > 1.0 || length_squared.is_nan() {
            return Err(InputError::WishTooLong);
        }
        if self.flags & INPUT_FLAG_RESERVED_MASK != 0 {
            return Err(InputError::ReservedBits);
        }
        Ok(())
    }

    /// Encodes the 17-byte `InputCmd` (no type byte) into `out`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when `out` is shorter than 17 bytes.
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, WireError> {
        let mut writer = Writer::new(out);
        writer.u32(self.tick)?;
        writer.f32(self.wish_x)?;
        writer.f32(self.wish_z)?;
        writer.i16(self.yaw)?;
        writer.i16(self.pitch)?;
        writer.u8(self.flags)?;
        Ok(writer.written())
    }

    /// Decodes a bare 17-byte `InputCmd` (no type byte).
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] on a short buffer and
    /// [`WireError::TrailingBytes`] when bytes follow the command.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(bytes);
        let cmd = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(cmd)
    }

    /// Encodes the 18-byte `PKT_INPUT` packet (type byte + `InputCmd`).
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when `out` is shorter than 18 bytes.
    pub fn encode_packet_into(&self, out: &mut [u8]) -> Result<usize, WireError> {
        let mut writer = Writer::new(out);
        writer.u8(PKT_INPUT)?;
        writer.u32(self.tick)?;
        writer.f32(self.wish_x)?;
        writer.f32(self.wish_z)?;
        writer.i16(self.yaw)?;
        writer.i16(self.pitch)?;
        writer.u8(self.flags)?;
        Ok(writer.written())
    }

    /// Decodes a complete 18-byte `PKT_INPUT` packet.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] on a short buffer,
    /// [`WireError::InvalidType`] on another packet type and
    /// [`WireError::TrailingBytes`] when extra bytes follow the packet.
    pub fn decode_packet(bytes: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(bytes);
        if reader.u8()? != PKT_INPUT {
            return Err(WireError::InvalidType);
        }
        let cmd = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(cmd)
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(Self {
            tick: reader.u32()?,
            wish_x: reader.f32()?,
            wish_z: reader.f32()?,
            yaw: reader.i16()?,
            pitch: reader.i16()?,
            flags: reader.u8()?,
        })
    }
}

/// Decodes the fixed 32-byte name field.
fn decode_name(raw: &[u8]) -> Result<FixedStr<NAME_MAX_LEN>, WireError> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    if end > NAME_MAX_LEN {
        return Err(WireError::InvalidName);
    }
    if raw
        .get(end..)
        .is_some_and(|rest| rest.iter().any(|&b| b != 0))
    {
        return Err(WireError::InvalidName);
    }
    let text = str::from_utf8(raw.get(..end).ok_or(WireError::InvalidName)?)
        .map_err(|_| WireError::InvalidName)?;
    if text.is_empty() || text.chars().any(char::is_control) {
        return Err(WireError::InvalidName);
    }
    Ok(FixedStr::from_text(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_token() -> Token {
        let mut bytes = [0_u8; TOKEN_LEN];
        for (index, slot) in bytes.iter_mut().enumerate() {
            *slot = u8::try_from(index).unwrap_or(0);
        }
        Token::from_bytes(bytes)
    }

    fn test_request() -> ConnectionRequest {
        ConnectionRequest::new(PROTOCOL_VERSION, test_token(), 3, "Ada").expect("valid request")
    }

    #[test]
    fn sizes_match_the_documented_composition() {
        assert_eq!(CONNECTION_REQUEST_SIZE, 1 + 2 + 16 + 1 + 32);
        assert_eq!(CONNECTION_REPLY_SIZE, 1 + 1 + 1);
        assert_eq!(ConnectionRequest::WIRE_SIZE, 52);
        assert_eq!(ConnectionReply::WIRE_SIZE, 3);
        assert_eq!(NAME_MAX_LEN, 31);
    }

    #[test]
    fn request_layout_is_exact_and_round_trips() {
        let request = test_request();
        let mut buffer = [0xAA_u8; CONNECTION_REQUEST_SIZE];
        let written = request.encode_into(&mut buffer).expect("encode");
        assert_eq!(written, CONNECTION_REQUEST_SIZE);
        assert_eq!(buffer[OFFSET_TYPE], PKT_CONEXION);
        assert_eq!(
            u16::from_le_bytes([buffer[OFFSET_VERSION], buffer[OFFSET_VERSION + 1]]),
            PROTOCOL_VERSION
        );
        assert_eq!(&buffer[OFFSET_TOKEN..OFFSET_SLOT], test_token().as_bytes());
        assert_eq!(buffer[OFFSET_SLOT], 3);
        assert_eq!(&buffer[OFFSET_NAME..OFFSET_NAME + 3], b"Ada");
        assert!(buffer[OFFSET_NAME + 3..].iter().all(|&b| b == 0));
        let decoded = ConnectionRequest::decode(&buffer).expect("decode");
        assert_eq!(decoded, request);
    }

    #[test]
    fn request_encode_reports_a_short_buffer() {
        let request = test_request();
        let mut too_short = [0_u8; CONNECTION_REQUEST_SIZE - 1];
        assert_eq!(
            request.encode_into(&mut too_short),
            Err(WireError::Truncated)
        );
    }

    #[test]
    fn request_decode_rejects_every_prefix() {
        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        let written = test_request().encode_into(&mut buffer).expect("encode");
        assert_eq!(written, CONNECTION_REQUEST_SIZE);
        for len in 0..CONNECTION_REQUEST_SIZE {
            assert_eq!(
                ConnectionRequest::decode(&buffer[..len]),
                Err(WireError::Truncated),
                "prefix of {len} bytes"
            );
        }
    }

    #[test]
    fn request_decode_rejects_bad_type_and_trailing_bytes() {
        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        test_request().encode_into(&mut buffer).expect("encode");
        let mut wrong = buffer;
        wrong[0] = 0x02;
        assert_eq!(
            ConnectionRequest::decode(&wrong),
            Err(WireError::InvalidType)
        );
        let mut longer = [0_u8; CONNECTION_REQUEST_SIZE + 1];
        longer[..CONNECTION_REQUEST_SIZE].copy_from_slice(&buffer);
        assert_eq!(
            ConnectionRequest::decode(&longer),
            Err(WireError::TrailingBytes)
        );
    }

    #[test]
    fn name_validation_rejects_empty_control_and_bad_utf8() {
        assert_eq!(
            ConnectionRequest::new(PROTOCOL_VERSION, test_token(), 1, ""),
            Err(WireError::InvalidName)
        );
        assert_eq!(
            ConnectionRequest::new(PROTOCOL_VERSION, test_token(), 1, "A\nB"),
            Err(WireError::InvalidName)
        );

        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        test_request().encode_into(&mut buffer).expect("encode");
        // Invalid UTF-8 in the name field.
        let mut bad_utf8 = buffer;
        bad_utf8[OFFSET_NAME] = 0xFF;
        assert_eq!(
            ConnectionRequest::decode(&bad_utf8),
            Err(WireError::InvalidName)
        );
        // Non-zero padding after the terminator.
        let mut bad_padding = buffer;
        bad_padding[CONNECTION_REQUEST_SIZE - 1] = 1;
        assert_eq!(
            ConnectionRequest::decode(&bad_padding),
            Err(WireError::InvalidName)
        );
        // Empty name (the first byte is the terminator).
        let mut empty = buffer;
        empty[OFFSET_NAME] = 0;
        assert_eq!(
            ConnectionRequest::decode(&empty),
            Err(WireError::InvalidName)
        );
        // Control character inside the name.
        let mut control = buffer;
        control[OFFSET_NAME] = 0x07;
        assert_eq!(
            ConnectionRequest::decode(&control),
            Err(WireError::InvalidName)
        );
        // 32 non-zero bytes leave no room for the terminator.
        let mut full = buffer;
        for byte in &mut full[OFFSET_NAME..] {
            *byte = b'a';
        }
        assert_eq!(
            ConnectionRequest::decode(&full),
            Err(WireError::InvalidName)
        );
    }

    #[test]
    fn long_name_is_truncated_on_a_character_boundary() {
        // 29 ASCII bytes + a 2-byte 'ñ' fill the 31-byte limit exactly; the
        // trailing "tra" is dropped whole.
        let long = "a".repeat(29) + "ñtra";
        let request = ConnectionRequest::new(PROTOCOL_VERSION, test_token(), 0, &long)
            .expect("name fits after truncation");
        assert_eq!(request.name.len(), 31);
        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        request.encode_into(&mut buffer).expect("encode");
        let decoded = ConnectionRequest::decode(&buffer).expect("decode");
        assert_eq!(decoded.name.as_str(), "a".repeat(29) + "ñ");
        assert_eq!(decoded.name.as_str(), request.name.as_str());
    }

    #[test]
    fn reply_layout_is_exact_and_round_trips() {
        for status in [
            ConnectionStatus::Accepted,
            ConnectionStatus::VersionIncompatible,
            ConnectionStatus::TokenInvalid,
            ConnectionStatus::HostFull,
            ConnectionStatus::InvalidName,
            ConnectionStatus::Timeout,
        ] {
            let reply = ConnectionReply::new(status, 7);
            let mut buffer = [0xAA_u8; CONNECTION_REPLY_SIZE];
            let written = reply.encode_into(&mut buffer).expect("encode");
            assert_eq!(written, CONNECTION_REPLY_SIZE);
            assert_eq!(buffer[OFFSET_TYPE], PKT_CONEXION);
            assert_eq!(buffer[OFFSET_REPLY_STATUS], status.as_u8());
            assert_eq!(buffer[OFFSET_REPLY_SLOT], 7);
            assert_eq!(ConnectionReply::decode(&buffer), Ok(reply));
            assert_eq!(status.is_accepted(), status == ConnectionStatus::Accepted);
        }
    }

    #[test]
    fn reply_decode_rejects_malformed_buffers() {
        let mut buffer = [0_u8; CONNECTION_REPLY_SIZE];
        ConnectionReply::new(ConnectionStatus::Accepted, 1)
            .encode_into(&mut buffer)
            .expect("encode");
        for len in 0..CONNECTION_REPLY_SIZE {
            assert_eq!(
                ConnectionReply::decode(&buffer[..len]),
                Err(WireError::Truncated)
            );
        }
        let mut wrong_type = buffer;
        wrong_type[0] = 0x01;
        assert_eq!(
            ConnectionReply::decode(&wrong_type),
            Err(WireError::InvalidType)
        );
        let mut unknown = buffer;
        unknown[1] = 99;
        assert_eq!(
            ConnectionReply::decode(&unknown),
            Err(WireError::UnknownStatus)
        );
        let mut longer = [0_u8; CONNECTION_REPLY_SIZE + 1];
        longer[..CONNECTION_REPLY_SIZE].copy_from_slice(&buffer);
        assert_eq!(
            ConnectionReply::decode(&longer),
            Err(WireError::TrailingBytes)
        );
    }

    #[test]
    fn token_comparison_is_constant_time_and_debug_is_redacted() {
        let token = test_token();
        let mut other = *token.as_bytes();
        assert!(token.constant_time_eq(token));
        assert_eq!(token, token);
        other[TOKEN_LEN - 1] ^= 1;
        let other = Token::from_bytes(other);
        assert!(!token.constant_time_eq(other));
        assert_ne!(token, other);
        assert_eq!(format!("{token:?}"), "Token(..)");
    }
}
