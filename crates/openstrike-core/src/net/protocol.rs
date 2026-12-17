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

/// Protocol version carried by `PKT_CONEXION` (fixed in `13a-2`).
pub const PROTOCOL_VERSION: u16 = 1;

/// Packet type of `PKT_CONEXION` (`06_REFERENCIA_GAME.md`).
pub const PKT_CONEXION: u8 = 0x05;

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

/// A wire value was missing, malformed or of an unknown kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The buffer ended before the field was complete.
    Truncated,
    /// The packet type byte is not `PKT_CONEXION`.
    InvalidType,
    /// The name is empty, not UTF-8, has control characters or bad padding.
    InvalidName,
    /// Bytes remain after the last field of the packet.
    TrailingBytes,
    /// The reply status byte is not a known [`ConnectionStatus`].
    UnknownStatus,
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("wire value is truncated"),
            Self::InvalidType => f.write_str("unexpected packet type"),
            Self::InvalidName => f.write_str("invalid player name"),
            Self::TrailingBytes => f.write_str("trailing bytes after the packet"),
            Self::UnknownStatus => f.write_str("unknown connection status"),
        }
    }
}

impl std::error::Error for WireError {}

/// Bounds-checked reader over one received packet.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Creates a reader at the start of `buf`.
    #[must_use]
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Bytes not read yet.
    #[inline]
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// Reads one byte.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when no byte is left.
    pub fn u8(&mut self) -> Result<u8, WireError> {
        let value = *self.buf.get(self.pos).ok_or(WireError::Truncated)?;
        self.pos += 1;
        Ok(value)
    }

    /// Reads a little-endian `u16`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than two bytes are left.
    pub fn u16(&mut self) -> Result<u16, WireError> {
        let low = self.u8()?;
        let high = self.u8()?;
        Ok(u16::from_le_bytes([low, high]))
    }

    /// Reads `len` bytes and returns a borrow of the input.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than `len` bytes are left.
    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8], WireError> {
        let end = self.pos.checked_add(len).ok_or(WireError::Truncated)?;
        let slice = self.buf.get(self.pos..end).ok_or(WireError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    /// Checks that every byte of the buffer was read.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::TrailingBytes`] when bytes remain.
    pub const fn finish(&self) -> Result<(), WireError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(WireError::TrailingBytes)
        }
    }
}

/// Bounds-checked writer into one caller-owned packet buffer.
#[derive(Debug)]
pub struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    /// Creates a writer at the start of `buf`.
    #[must_use]
    pub const fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Bytes written so far.
    #[inline]
    #[must_use]
    pub const fn written(&self) -> usize {
        self.pos
    }

    /// Writes one byte.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when the buffer has no room left.
    pub fn u8(&mut self, value: u8) -> Result<(), WireError> {
        let slot = self.buf.get_mut(self.pos).ok_or(WireError::Truncated)?;
        *slot = value;
        self.pos += 1;
        Ok(())
    }

    /// Writes a little-endian `u16`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than two bytes are left.
    pub fn u16(&mut self, value: u16) -> Result<(), WireError> {
        self.bytes(&value.to_le_bytes())
    }

    /// Writes every byte of `bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when the buffer is too short.
    pub fn bytes(&mut self, bytes: &[u8]) -> Result<(), WireError> {
        let end = self
            .pos
            .checked_add(bytes.len())
            .ok_or(WireError::Truncated)?;
        let dst = self
            .buf
            .get_mut(self.pos..end)
            .ok_or(WireError::Truncated)?;
        dst.copy_from_slice(bytes);
        self.pos = end;
        Ok(())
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
