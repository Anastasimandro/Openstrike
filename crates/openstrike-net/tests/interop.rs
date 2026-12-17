// Copyright (c) 2026 OpenStrike Project
// interop.rs is part of OpenStrike.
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

//! Interoperability test against the real C ENet 1.3.18 (`13a-4`, `H-16`).
//!
//! The C client (`ci/interop/enet_client.c`) is built only inside the
//! `net-interop` CI job from the pinned official ENet 1.3.18 source. The job
//! passes its path in `ENET_INTEROP_CLIENT`; without that variable (the normal
//! `cargo test` jobs) the test does nothing because the C binary does not
//! exist on those runners. When the variable is set, the Rust host runs on
//! loopback, the C client connects, both channels are exchanged in both
//! directions and the C client disconnects cleanly.

use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use openstrike_core::net::protocol::PacketType;
use openstrike_net::{NetEvent, PeerId, Transport};

const TEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Payloads exchanged with the C client; `ci/interop/enet_client.c` holds the
/// same byte arrays.
const RELIABLE_FROM_C: [u8; 8] = [0x07, 0x10, 0x00, 0x78, 0x56, 0x34, 0x12, 0x01];
const REALTIME_FROM_C: [u8; 18] = [
    0x02, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
    0x01, 0x02,
];
const RELIABLE_REPLY: [u8; 8] = [0x07, 0xAA, 0x55, 0x01, 0x02, 0x03, 0x04, 0x09];
const REALTIME_REPLY: [u8; 15] = [
    0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[test]
fn rust_host_interoperates_with_the_c_enet_1_3_18_client() {
    let Ok(client_bin) = std::env::var("ENET_INTEROP_CLIENT") else {
        eprintln!("ENET_INTEROP_CLIENT is not set; the C ENet client is built only in net-interop");
        return;
    };

    let mut server =
        Transport::bind("127.0.0.1:0".parse::<SocketAddr>().expect("address")).expect("host bind");
    let port = server.local_addr().port();
    let mut child = Command::new(&client_bin)
        .arg("127.0.0.1")
        .arg(port.to_string())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn the C ENet client");

    let deadline = Instant::now() + TEST_TIMEOUT;
    let mut peer: Option<PeerId> = None;
    let mut got_reliable = false;
    let mut got_realtime = false;
    let mut sent_reliable = false;
    let mut sent_realtime = false;
    let mut disconnected = false;

    while Instant::now() < deadline && !disconnected {
        server.flush();
        loop {
            let event = server.poll().expect("host poll");
            let Some(event) = event else {
                break;
            };
            match event {
                NetEvent::Connected { peer: connected } => {
                    assert!(peer.is_none(), "the C client connects once");
                    peer = Some(connected);
                }
                NetEvent::Receive {
                    kind,
                    channel,
                    payload,
                    ..
                } => {
                    if channel == 0 {
                        assert_eq!(kind, PacketType::Event);
                        assert!(!got_reliable, "one reliable packet from the C client");
                        assert_eq!(payload, RELIABLE_FROM_C.as_slice());
                        got_reliable = true;
                    } else {
                        assert_eq!(channel, 1);
                        assert_eq!(kind, PacketType::Input);
                        assert!(!got_realtime, "one real-time packet from the C client");
                        assert_eq!(payload, REALTIME_FROM_C.as_slice());
                        got_realtime = true;
                    }
                }
                NetEvent::Disconnected { .. } => disconnected = true,
            }
        }
        if let Some(active) = peer {
            if got_reliable && !sent_reliable {
                server
                    .send_reliable(active, PacketType::Event, &RELIABLE_REPLY)
                    .expect("reliable reply");
                sent_reliable = true;
            }
            if got_realtime && !sent_realtime {
                server
                    .send_realtime(active, PacketType::Snapshot, &REALTIME_REPLY)
                    .expect("real-time reply");
                sent_realtime = true;
            }
        }
        if !disconnected {
            thread::sleep(Duration::from_millis(1));
        }
    }

    // Wait for the C client to end, then fail with its status if it did not
    // reach the clean exit path.
    let mut status = None;
    while Instant::now() < deadline && status.is_none() {
        status = child.try_wait().expect("wait for the C client");
        if status.is_none() {
            thread::sleep(Duration::from_millis(1));
        }
    }
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("the C ENet client did not finish in time");
    };
    assert!(status.success(), "the C ENet client failed: {status}");
    assert!(peer.is_some(), "the C client connected");
    assert!(got_reliable, "channel 0 payload from C");
    assert!(got_realtime, "channel 1 payload from C");
    assert!(sent_reliable && sent_realtime, "both replies sent");
    assert!(disconnected, "the C client disconnected cleanly");
}
