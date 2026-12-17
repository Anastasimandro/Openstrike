// Copyright (c) 2026 OpenStrike Project
// loopback.rs is part of OpenStrike.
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

//! Headless loopback test of the network transport (`13a-4`).
//!
//! No window and no SDL: one host and one client on `127.0.0.1` with
//! ephemeral ports. It connects, sends on channels 0 and 1, reassembles an
//! 8,000 B reliable message, rejects a 1,201 B real-time packet at the source,
//! detects a clean disconnect and the connect timeout, and proves that invalid
//! packets are discarded and counted without a panic.
//! The counters need the default `net-stats` feature.

#![cfg(feature = "net-stats")]

use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use openstrike_core::net::protocol::{PacketType, Token, PKT_EVENTO, PKT_INPUT, PKT_SNAPSHOT};
use openstrike_net::{
    ClientSession, ClientState, HostSession, NetEvent, PeerId, Transport, TransportError,
    CONNECT_TIMEOUT_MS, REALTIME_PAYLOAD_MAX,
};
use rusty_enet::Packet;

const TEST_TIMEOUT: Duration = Duration::from_secs(3);
const TEST_TOKEN: &[u8; 16] = b"LOOPBACK_TOKEN_1";

/// One connected pair of transports on loopback.
struct Pair {
    server: Transport,
    client: Transport,
    server_peer: PeerId,
    client_peer: PeerId,
}

fn loopback() -> SocketAddr {
    "127.0.0.1:0".parse().expect("loopback address")
}

fn wait_until<F: FnMut() -> bool>(timeout: Duration, mut condition: F) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn connected_pair() -> Pair {
    let mut server = Transport::bind(loopback()).expect("server bind");
    let addr = server.local_addr();
    let mut client = Transport::bind(loopback()).expect("client bind");
    let mut client_peer = client.connect(addr).expect("client connect");
    let mut server_peer = None;
    let mut client_connected = false;
    let done = wait_until(TEST_TIMEOUT, || {
        server.flush();
        client.flush();
        if let Ok(Some(NetEvent::Connected { peer })) = server.poll() {
            server_peer = Some(peer);
        }
        if !client_connected {
            if let Ok(Some(NetEvent::Connected { peer })) = client.poll() {
                client_peer = peer;
                client_connected = true;
            }
        }
        server_peer.is_some() && client_connected
    });
    assert!(done, "loopback connect timed out");
    Pair {
        server,
        client,
        server_peer: server_peer.expect("server peer"),
        client_peer,
    }
}

/// Pumps both ends until `receiver` yields a receive event or the timeout ends.
fn receive_event<'a>(
    sender: &mut Transport,
    receiver: &'a mut Transport,
    timeout: Duration,
) -> Option<NetEvent<'a>> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        sender.flush();
        match receiver.poll().expect("receiver poll") {
            Some(event) => {
                if matches!(&event, NetEvent::Receive { .. }) {
                    return Some(event);
                }
            }
            None => thread::sleep(Duration::from_millis(1)),
        }
    }
    None
}

fn patterned_packet(first: u8, len: usize, step: usize) -> Vec<u8> {
    let mut data = vec![first; len.max(1)];
    for (index, byte) in data.iter_mut().enumerate().skip(1) {
        *byte = u8::try_from((index * step) % 251).unwrap_or(0);
    }
    data
}

#[test]
fn connects_over_loopback_and_exchanges_bytes_on_both_channels() {
    let mut pair = connected_pair();

    // Channel 0: reliable, ordered (`PKT_EVENTO`).
    let reliable = patterned_packet(PKT_EVENTO, 12, 7);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &reliable)
        .expect("reliable send");
    let event = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("server receives the reliable packet");
    match event {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(channel, 0, "events use channel 0");
            assert_eq!(payload, reliable.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }

    // Channel 1: unreliable sequenced (`PKT_INPUT` client to host, then a
    // `PKT_SNAPSHOT` back from the host).
    let input = patterned_packet(PKT_INPUT, 18, 3);
    pair.client
        .send_realtime(pair.client_peer, PacketType::Input, &input)
        .expect("input send");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("server receives the input");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Input);
            assert_eq!(channel, 1, "input uses channel 1");
            assert_eq!(payload, input.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }

    let snapshot = patterned_packet(PKT_SNAPSHOT, 15, 5);
    pair.server
        .send_realtime(pair.server_peer, PacketType::Snapshot, &snapshot)
        .expect("snapshot send");
    let received = receive_event(&mut pair.server, &mut pair.client, TEST_TIMEOUT)
        .expect("client receives the snapshot");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Snapshot);
            assert_eq!(channel, 1);
            assert_eq!(payload, snapshot.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }
}

#[test]
fn reliable_message_of_8000_bytes_arrives_complete() {
    let mut pair = connected_pair();
    let big = patterned_packet(PKT_EVENTO, 8_000, 11);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &big)
        .expect("8,000 B reliable send");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("server receives the fragmented message");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(channel, 0);
            assert_eq!(payload.len(), 8_000);
            assert_eq!(payload, big.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }
    assert_eq!(pair.client.stats().bytes_sent, 8_000);
    assert_eq!(pair.server.stats().bytes_received, 8_000);
}

#[test]
fn realtime_payload_of_1201_bytes_is_rejected_at_the_source() {
    let mut pair = connected_pair();
    assert_eq!(REALTIME_PAYLOAD_MAX, 1200);
    let too_big = patterned_packet(PKT_INPUT, 1_201, 1);
    match pair
        .client
        .send_realtime(pair.client_peer, PacketType::Input, &too_big)
    {
        Err(TransportError::TooLarge { len, max }) => {
            assert_eq!(len, 1_201);
            assert_eq!(max, 1_200);
        }
        other => panic!("expected TooLarge, got {other:?}"),
    }
    assert_eq!(pair.client.stats().discarded_size, 1);
    assert_eq!(pair.client.stats().packets_sent, 0);

    // Nothing of the rejected packet reaches the peer.
    for _ in 0..5 {
        pair.client.flush();
        assert!(pair.server.poll().expect("server poll").is_none());
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(pair.server.stats().packets_received, 0);
}

#[test]
fn clean_disconnect_is_detected_on_both_sides() {
    let mut pair = connected_pair();
    pair.client
        .disconnect_later(pair.client_peer)
        .expect("client disconnect request");
    let mut server_gone = false;
    let mut client_gone = false;
    let done = wait_until(TEST_TIMEOUT, || {
        pair.client.flush();
        pair.server.flush();
        while let Ok(Some(event)) = pair.server.poll() {
            if matches!(event, NetEvent::Disconnected { .. }) {
                server_gone = true;
            }
        }
        while let Ok(Some(event)) = pair.client.poll() {
            if matches!(event, NetEvent::Disconnected { .. }) {
                client_gone = true;
            }
        }
        server_gone && client_gone
    });
    assert!(
        done,
        "clean disconnect not detected: server_gone={server_gone}, client_gone={client_gone}"
    );
    assert_eq!(pair.server.connected_peer_count(), 0);
    assert_eq!(pair.client.connected_peer_count(), 0);
}

#[test]
fn connection_timeout_is_reported_when_the_host_never_answers() {
    let token = Token::from_bytes(*TEST_TOKEN);
    let host = HostSession::on_port(token, 0).expect("silent host");
    let addr = SocketAddr::from(([127, 0, 0, 1], host.local_addr().port()));
    let mut client = ClientSession::connect(token, "Ada", 1, addr, 0).expect("client");
    client.service(10).expect("client service");
    assert!(matches!(client.state(), ClientState::Connecting { .. }));
    client
        .service(CONNECT_TIMEOUT_MS + 1)
        .expect("client timeout sweep");
    assert_eq!(client.state(), ClientState::TimedOut);
    assert!(client.log().contains("connect timeout"));
}

#[test]
fn invalid_packets_are_discarded_counted_and_never_panic() {
    let mut pair = connected_pair();
    let unknown: &[u8] = &[0x99, 0x00, 0x00];
    let wrong_channel = patterned_packet(PKT_EVENTO, 8, 2);
    let truncated = patterned_packet(PKT_INPUT, 10, 2);
    let oversize = patterned_packet(PKT_INPUT, REALTIME_PAYLOAD_MAX + 1, 2);
    {
        let host = pair.client.host_mut();
        let peer = host
            .get_peer_mut(rusty_enet::PeerID(pair.client_peer.0))
            .expect("client peer");
        // Unknown packet type on channel 1.
        peer.send(1, &Packet::unreliable(unknown))
            .expect("raw unknown type");
        // Event type on the real-time channel 1.
        peer.send(1, &Packet::unreliable(wrong_channel.as_slice()))
            .expect("raw wrong channel");
        // Truncated input packet on channel 1.
        peer.send(1, &Packet::unreliable(truncated.as_slice()))
            .expect("raw truncated packet");
        // Real-time packet over the 1,200 B limit, bypassing send_realtime.
        peer.send(1, &Packet::unreliable(oversize.as_slice()))
            .expect("raw oversize packet");
    }

    // A foreign UDP datagram that is not ENet protocol traffic at all.
    let foreign = UdpSocket::bind(loopback()).expect("foreign socket");
    foreign
        .send_to(&[0xFF; 32], pair.server.local_addr())
        .expect("foreign datagram");

    // A valid packet sent after all the malformed ones is still delivered.
    let valid = patterned_packet(PKT_EVENTO, 8, 13);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &valid)
        .expect("valid packet after the malformed ones");
    let deadline = Instant::now() + TEST_TIMEOUT;
    let mut delivered = false;
    while Instant::now() < deadline && !delivered {
        pair.client.flush();
        while let Ok(Some(event)) = pair.server.poll() {
            if let NetEvent::Receive {
                kind,
                channel,
                payload,
                ..
            } = event
            {
                assert_eq!(kind, PacketType::Event);
                assert_eq!(channel, 0);
                assert_eq!(payload, valid.as_slice());
                delivered = true;
            }
        }
        if !delivered {
            thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(delivered, "the valid packet must still be delivered");
    let stats = pair.server.stats();
    assert_eq!(stats.discarded_type, 2, "unknown type + wrong channel");
    assert_eq!(stats.discarded_size, 2, "truncated + oversize packet");
    assert_eq!(stats.packets_received, 1);
}
