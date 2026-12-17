// Copyright (c) 2026 OpenStrike Project
// decoder_smoke.rs is part of OpenStrike.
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

//! Deterministic fuzz smoke over the decoders of `13a-2`/`13a-3` (`13a-4`).
//!
//! The `net-loopback` CI job runs this test on Linux and Windows. Arbitrary
//! bytes fed to `ConnectionRequest::decode`, `ConnectionReply::decode`,
//! `PacketType::try_from` and the `Reader`/`Writer` pair must always return
//! `Ok` or `Err`, never panic. The `fuzz_decode_connection` libFuzzer target
//! of `13a-2` stays the 60 s step of the `fuzz-smoke` job.

use openstrike_core::net::protocol::{
    ConnectionReply, ConnectionRequest, PacketType, Reader, WireError, Writer,
};

struct Xorshift32(u32);

impl Xorshift32 {
    fn next(&mut self) -> u32 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.0 = value;
        value
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.next() & 0xFF).unwrap_or(0)
    }
}

#[test]
fn decoders_never_panic_on_deterministic_random_bytes() {
    let mut rng = Xorshift32(0x1357_9BDF);
    // The valid type bytes and a few invalid ones, so both paths are hit.
    let types = [
        0x01_u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x00, 0x08, 0x99, 0xFF,
    ];
    let mut buffer = [0_u8; 80];

    for iteration in 0..4_000_usize {
        let len = iteration % (buffer.len() + 1);
        for byte in buffer.iter_mut().take(len) {
            *byte = rng.byte();
        }
        if len > 0 && iteration % 2 == 0 {
            buffer[0] = types[iteration % types.len()];
        }
        let data = &buffer[..len];

        // The type parser accepts only the seven defined bytes.
        for value in 0..=255_u8 {
            let parsed = PacketType::try_from(value);
            let known = (0x01..=0x07).contains(&value);
            assert_eq!(parsed.is_ok(), known, "type byte {value:#04X}");
            if let Ok(kind) = parsed {
                assert_eq!(kind.as_u8(), value);
                assert!(kind.minimum_len() >= 1);
                assert!(kind.channel() <= 1);
            }
        }

        // Both connection decoders are total over arbitrary input.
        let _ = ConnectionRequest::decode(data);
        let _ = ConnectionReply::decode(data);

        // The reader consumes fields only within the buffer bounds.
        let mut reader = Reader::new(data);
        let _ = reader.u8();
        let _ = reader.u16();
        let _ = reader.u32();
        let _ = reader.i16();
        let _ = reader.f32();
        let _ = reader.bytes(len / 3);
        assert!(reader.remaining() <= len);
        let _ = reader.finish();

        // A writer into a smaller scratch buffer reports Truncated, never panics.
        let mut scratch = [0_u8; 64];
        let scratch_len = len % 64;
        let mut writer = Writer::new(&mut scratch[..scratch_len]);
        let _ = writer.u8(rng.byte());
        let _ = writer.u16(u16::try_from(rng.next() & 0xFFFF).unwrap_or(0));
        let _ = writer.u32(rng.next());
        let raw = rng.next();
        let low = u8::try_from(raw & 0xFF).unwrap_or(0);
        let high = u8::try_from((raw >> 8) & 0xFF).unwrap_or(0);
        let _ = writer.i16(i16::from_le_bytes([low, high]));
        let _ = writer.f32(f32::from_bits(rng.next()));
        let _ = writer.bytes(data);
        assert_eq!(writer.written() + writer.remaining(), scratch_len);
    }
}

#[test]
fn packet_type_minimum_lengths_are_bounded() {
    for value in 0x01..=0x07_u8 {
        let kind = PacketType::try_from(value).expect("known type");
        let minimum = kind.minimum_len();
        assert!((1..=18).contains(&minimum), "{kind:?} minimum {minimum}");
    }
    assert_eq!(PacketType::try_from(0x00), Err(WireError::InvalidType));
}
