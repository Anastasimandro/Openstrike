// Copyright (c) 2026 OpenStrike Project
// wire.rs is part of OpenStrike.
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

//! Explicit little-endian wire codec (`13a-3`, `04_REFERENCIA_C99.md` §10).
//!
//! [`Reader`] and [`Writer`] handle fixed-width fields (`u8`, `u16`, `u32`,
//! `i16`, `f32`) and raw byte runs with bounds checks on every access. No
//! cast reads a struct from the wire, every read returns
//! [`WireError::Truncated`] when the buffer is short, and nothing allocates.

use core::fmt;

/// A wire value was missing, malformed or of an unknown kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The buffer ended before the field was complete, or had no room for it.
    Truncated,
    /// The packet type byte is unknown or not the expected one.
    InvalidType,
    /// The name is empty, not UTF-8, has control characters or bad padding.
    InvalidName,
    /// Bytes remain after the last field of the packet.
    TrailingBytes,
    /// The reply status byte is not a known status.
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
    #[inline]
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
    #[inline]
    pub fn u16(&mut self) -> Result<u16, WireError> {
        let low = self.u8()?;
        let high = self.u8()?;
        Ok(u16::from_le_bytes([low, high]))
    }

    /// Reads a little-endian `u32`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than four bytes are left.
    pub fn u32(&mut self) -> Result<u32, WireError> {
        let mut raw = [0_u8; 4];
        raw.copy_from_slice(self.bytes(4)?);
        Ok(u32::from_le_bytes(raw))
    }

    /// Reads a little-endian `i16`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than two bytes are left.
    #[inline]
    pub fn i16(&mut self) -> Result<i16, WireError> {
        let low = self.u8()?;
        let high = self.u8()?;
        Ok(i16::from_le_bytes([low, high]))
    }

    /// Reads a little-endian IEEE-754 `f32` (bits are preserved exactly).
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than four bytes are left.
    pub fn f32(&mut self) -> Result<f32, WireError> {
        let mut raw = [0_u8; 4];
        raw.copy_from_slice(self.bytes(4)?);
        Ok(f32::from_le_bytes(raw))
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

    /// Bytes still free in the buffer.
    #[inline]
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// Writes one byte.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when the buffer has no room left.
    #[inline]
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
    #[inline]
    pub fn u16(&mut self, value: u16) -> Result<(), WireError> {
        self.bytes(&value.to_le_bytes())
    }

    /// Writes a little-endian `u32`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than four bytes are left.
    pub fn u32(&mut self, value: u32) -> Result<(), WireError> {
        self.bytes(&value.to_le_bytes())
    }

    /// Writes a little-endian `i16`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than two bytes are left.
    #[inline]
    pub fn i16(&mut self, value: i16) -> Result<(), WireError> {
        self.bytes(&value.to_le_bytes())
    }

    /// Writes a little-endian IEEE-754 `f32` (bits are preserved exactly).
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] when fewer than four bytes are left.
    pub fn f32(&mut self, value: f32) -> Result<(), WireError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_width_round_trips_in_little_endian() {
        let mut buffer = [0xAA_u8; 32];
        let mut writer = Writer::new(&mut buffer);
        writer.u8(0x7F).expect("u8");
        writer.u16(0x1234).expect("u16");
        writer.u32(0xDEAD_BEEF).expect("u32");
        writer.i16(-300).expect("i16");
        writer.f32(-12.5).expect("f32");
        writer.bytes(&[1, 2, 3]).expect("bytes");
        let written = writer.written();
        assert_eq!(written, 1 + 2 + 4 + 2 + 4 + 3);
        assert_eq!(writer.remaining(), 32 - written);

        // Explicit little-endian layout, not a struct cast.
        assert_eq!(buffer[0], 0x7F);
        assert_eq!(&buffer[1..3], &[0x34, 0x12]);
        assert_eq!(&buffer[3..7], &[0xEF, 0xBE, 0xAD, 0xDE]);
        assert_eq!(i16::from_le_bytes([buffer[7], buffer[8]]), -300);
        assert_eq!(
            f32::from_le_bytes([buffer[9], buffer[10], buffer[11], buffer[12]]),
            -12.5
        );
        assert_eq!(&buffer[13..16], &[1, 2, 3]);

        let mut reader = Reader::new(&buffer[..written]);
        assert_eq!(reader.u8(), Ok(0x7F));
        assert_eq!(reader.u16(), Ok(0x1234));
        assert_eq!(reader.u32(), Ok(0xDEAD_BEEF));
        assert_eq!(reader.i16(), Ok(-300));
        assert_eq!(reader.f32(), Ok(-12.5));
        assert_eq!(reader.bytes(3), Ok(&[1, 2, 3][..]));
        assert_eq!(reader.remaining(), 0);
        assert_eq!(reader.finish(), Ok(()));
    }

    #[test]
    fn reader_rejects_every_prefix_with_truncated() {
        let mut buffer = [0_u8; 13];
        let mut writer = Writer::new(&mut buffer);
        writer.u8(1).expect("u8");
        writer.u16(2).expect("u16");
        writer.u32(3).expect("u32");
        writer.i16(4).expect("i16");
        writer.f32(5.5).expect("f32");
        for len in 0..buffer.len() {
            let mut reader = Reader::new(&buffer[..len]);
            let full = reader.u8().is_ok()
                && reader.u16().is_ok()
                && reader.u32().is_ok()
                && reader.i16().is_ok()
                && reader.f32().is_ok();
            assert!(!full, "a {len}-byte prefix must not decode every field");
        }
        let mut short = Reader::new(&buffer[..3]);
        assert_eq!(short.u32(), Err(WireError::Truncated));
        let mut short = Reader::new(&buffer[..1]);
        assert_eq!(short.u16(), Err(WireError::Truncated));
        assert_eq!(short.i16(), Err(WireError::Truncated));
        assert_eq!(short.f32(), Err(WireError::Truncated));
        assert_eq!(short.bytes(usize::MAX), Err(WireError::Truncated));
    }

    #[test]
    fn writer_reports_a_short_buffer_without_partial_overwrite() {
        let mut buffer = [0xCC_u8; 2];
        let mut writer = Writer::new(&mut buffer);
        assert_eq!(writer.u32(0x1122_3344), Err(WireError::Truncated));
        assert_eq!(writer.written(), 0);
        assert_eq!(writer.u16(0xABCD), Ok(()));
        assert_eq!(writer.u8(1), Err(WireError::Truncated));
        assert_eq!(writer.remaining(), 0);
    }

    #[test]
    fn finish_reports_trailing_bytes() {
        let buffer = [1_u8, 2];
        let mut reader = Reader::new(&buffer);
        assert_eq!(reader.u8(), Ok(1));
        assert_eq!(reader.finish(), Err(WireError::TrailingBytes));
        assert_eq!(reader.u8(), Ok(2));
        assert_eq!(reader.finish(), Ok(()));
    }

    #[test]
    fn float_bits_including_nan_are_preserved() {
        let value = f32::from_bits(0x7FC0_1234);
        let mut buffer = [0_u8; 4];
        let mut writer = Writer::new(&mut buffer);
        writer.f32(value).expect("f32");
        let mut reader = Reader::new(&buffer);
        let decoded = reader.f32().expect("f32");
        assert_eq!(decoded.to_bits(), value.to_bits());
    }
}
