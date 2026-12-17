// Copyright (c) 2026 OpenStrike Project
// handshake_loopback.rs is part of OpenStrike.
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

//! Loopback tests of the host, the peers and the `PKT_CONEXION` handshake
//! (`13a-2`). No window, no SDL: only UDP sockets on localhost.

use std::net::SocketAddr;
use std::thread;
use std::time::{Duration, Instant};

use openstrike_core::net::protocol::{
    ConnectionReply, ConnectionRequest, ConnectionStatus, PacketType, Token,
    CONNECTION_REQUEST_SIZE, PROTOCOL_VERSION,
};
use openstrike_net::{
    ClientSession, ClientState, HostSession, Transport, TransportEvent, DEFAULT_PORT,
    HANDSHAKE_TIMEOUT_MS, PEER_LIMIT, REMOTE_PLAYER_SLOTS, TRANSIENT_PEER_SLOTS,
};

const TEST_TOKEN: &[u8; 16] = b"SECRET_TOKEN_123";
const WRONG_TOKEN: &[u8; 16] = b"WRONG__TOKEN_456";
const TEST_TIMEOUT: Duration = Duration::from_secs(3);

fn token() -> Token {
    Token::from_bytes(*TEST_TOKEN)
}

fn wrong_token() -> Token {
    Token::from_bytes(*WRONG_TOKEN)
}

fn now_ms(start: &Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn connect_addr(host: &HostSession) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], host.local_addr().port()))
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

fn start_client(
    host: &mut HostSession,
    token: Token,
    name: &str,
    slot: u8,
    start: &Instant,
) -> ClientSession {
    let mut client =
        ClientSession::connect(token, name, slot, connect_addr(host), 0).expect("client connect");
    let now = now_ms(start);
    host.service(now).expect("host service");
    client.service(now).expect("client service");
    client
}

fn pump(host: &mut HostSession, client: &mut ClientSession, start: &Instant) {
    let now = now_ms(start);
    host.service(now).expect("host service");
    client.service(now).expect("client service");
}

fn wait_client_done(host: &mut HostSession, client: &mut ClientSession, start: &Instant) -> bool {
    wait_until(TEST_TIMEOUT, || {
        pump(host, client, start);
        matches!(
            client.state(),
            ClientState::Accepted { .. } | ClientState::Rejected { .. } | ClientState::TimedOut
        )
    })
}

fn wait_host_released(
    host: &mut HostSession,
    client: &mut ClientSession,
    start: &Instant,
    predicate: impl Fn(&HostSession) -> bool,
) -> bool {
    wait_until(TEST_TIMEOUT, || {
        pump(host, client, start);
        predicate(host)
    })
}

fn send_raw_request(
    host: &mut HostSession,
    request: &ConnectionRequest,
    start: &Instant,
) -> ConnectionReply {
    let mut transport = Transport::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("raw bind");
    let peer = transport.connect(connect_addr(host)).expect("raw connect");
    let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
    let len = request.encode_into(&mut buffer).expect("request encode");
    let mut sent = false;
    let mut reply = None;
    let done = wait_until(TEST_TIMEOUT, || {
        let now = now_ms(start);
        host.service(now).expect("host service");
        while let Some(event) = transport.service().expect("raw service") {
            match event {
                TransportEvent::Connect { .. } if !sent => {
                    transport
                        .send_reliable(
                            peer,
                            PacketType::Connection,
                            buffer.get(..len).unwrap_or(&[]),
                        )
                        .expect("raw send");
                    sent = true;
                }
                TransportEvent::Receive {
                    len,
                    payload,
                    channel,
                    ..
                } => {
                    assert_eq!(channel, 0, "the reply uses the reliable channel");
                    if let Ok(decoded) = ConnectionReply::decode(payload.get(..len).unwrap_or(&[]))
                    {
                        reply = Some(decoded);
                        return true;
                    }
                }
                _ => {}
            }
        }
        reply.is_some()
    });
    assert!(
        done,
        "no reply to the raw request; host log: {:?}",
        host.log()
    );
    reply.expect("reply decoded")
}

#[test]
fn host_listens_on_default_port_and_accepts_one_client() {
    let start = Instant::now();
    assert_eq!(PEER_LIMIT, 10);
    assert_eq!(REMOTE_PLAYER_SLOTS, 9);
    assert_eq!(TRANSIENT_PEER_SLOTS, 1);
    assert_eq!(DEFAULT_PORT, 27015);

    let mut host = HostSession::new(token()).expect("host on UDP 27015");
    assert_eq!(host.local_addr().port(), DEFAULT_PORT);
    assert_eq!(host.local_client_connected_peers(), 0);

    let mut client = start_client(&mut host, token(), "Ada", 2, &start);
    assert!(wait_client_done(&mut host, &mut client, &start));
    match client.state() {
        ClientState::Accepted { slot, .. } => assert_eq!(slot, 2),
        other => panic!("expected Accepted, got {other:?}"),
    }
    assert_eq!(host.player_count(), 1);
    assert_eq!(host.pending_count(), 0);
    let player = host.remote_player(2).expect("slot 2 accepted");
    assert_eq!(player.name.as_str(), "Ada");
    assert_eq!(host.counters().accepted, 1);
    // The host owns its own client host and never connects it to itself.
    assert_eq!(host.local_client_connected_peers(), 0);
    assert!(host.log().contains("accepted"));
    assert!(client.log().contains("accepted in slot 2"));
}

#[test]
fn wrong_token_is_rejected_and_never_logged() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let mut client = start_client(&mut host, wrong_token(), "Mallory", 1, &start);
    assert!(wait_client_done(&mut host, &mut client, &start));
    match client.state() {
        ClientState::Rejected { status, .. } => {
            assert_eq!(status, ConnectionStatus::TokenInvalid);
        }
        other => panic!("expected Rejected(TokenInvalid), got {other:?}"),
    }
    assert_eq!(host.player_count(), 0);
    assert_eq!(host.counters().rejected_token, 1);
    assert!(host.log().contains("rejected: token invalid"));
    assert!(wait_host_released(&mut host, &mut client, &start, |h| {
        h.pending_count() == 0 && h.counters().disconnected >= 1
    }));

    // The token never appears in either log, nor in the Debug output.
    for index in 0..host.log().len() {
        if let Some(line) = host.log().line(index) {
            assert!(
                !line.contains("SECRET_TOKEN_123"),
                "host log leaked the token"
            );
            assert!(
                !line.contains("WRONG__TOKEN_456"),
                "host log leaked the token"
            );
        }
    }
    for index in 0..client.log().len() {
        if let Some(line) = client.log().line(index) {
            assert!(
                !line.contains("SECRET_TOKEN_123"),
                "client log leaked the token"
            );
            assert!(
                !line.contains("WRONG__TOKEN_456"),
                "client log leaked the token"
            );
        }
    }
    assert_eq!(format!("{:?}", token()), "Token(..)");
}

#[test]
fn different_protocol_version_is_rejected() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let request =
        ConnectionRequest::new(PROTOCOL_VERSION + 1, token(), 1, "Eve").expect("valid request");
    let reply = send_raw_request(&mut host, &request, &start);
    assert_eq!(reply.status, ConnectionStatus::VersionIncompatible);
    assert_eq!(reply.assigned_slot, 0);
    assert_eq!(host.player_count(), 0);
    assert_eq!(host.counters().rejected_version, 1);
    assert!(host.log().contains("rejected: version incompatible"));
}

#[test]
fn invalid_name_is_rejected_by_the_host() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let request =
        ConnectionRequest::new(PROTOCOL_VERSION, token(), 1, "Eve").expect("valid request");
    let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
    request.encode_into(&mut buffer).expect("encode");
    // Put a control character in the name field (offset 20) and send raw bytes.
    buffer[20] = 0x07;
    let mut transport = Transport::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("raw bind");
    let peer = transport.connect(connect_addr(&host)).expect("raw connect");
    let mut sent = false;
    let mut reply = None;
    let done = wait_until(TEST_TIMEOUT, || {
        let now = now_ms(&start);
        host.service(now).expect("host service");
        while let Some(event) = transport.service().expect("raw service") {
            match event {
                TransportEvent::Connect { .. } if !sent => {
                    transport
                        .send_reliable(peer, PacketType::Connection, &buffer)
                        .expect("raw send");
                    sent = true;
                }
                TransportEvent::Receive {
                    len,
                    payload,
                    channel,
                    ..
                } => {
                    assert_eq!(channel, 0);
                    if let Ok(decoded) = ConnectionReply::decode(payload.get(..len).unwrap_or(&[]))
                    {
                        reply = Some(decoded);
                        return true;
                    }
                }
                _ => {}
            }
        }
        reply.is_some()
    });
    assert!(done, "no reply to the invalid-name request");
    let reply = reply.expect("reply decoded");
    assert_eq!(reply.status, ConnectionStatus::InvalidName);
    assert_eq!(host.counters().rejected_name, 1);
    assert_eq!(host.player_count(), 0);
}

#[test]
fn full_host_rejects_temporarily_without_a_crash() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let mut clients: [Option<ClientSession>; 9] = std::array::from_fn(|_| None);
    for slot in 1..=9_u8 {
        let name = format!("Player{slot}");
        let mut client = start_client(&mut host, token(), &name, slot, &start);
        assert!(wait_client_done(&mut host, &mut client, &start));
        match client.state() {
            ClientState::Accepted { slot: assigned, .. } => assert_eq!(assigned, slot),
            other => panic!("expected Accepted for slot {slot}, got {other:?}"),
        }
        clients[usize::from(slot - 1)] = Some(client);
    }
    assert_eq!(host.player_count(), 9);

    let mut extra = start_client(&mut host, token(), "Player10", 1, &start);
    assert!(wait_client_done(&mut host, &mut extra, &start));
    match extra.state() {
        ClientState::Rejected { status, .. } => assert_eq!(status, ConnectionStatus::HostFull),
        other => panic!("expected Rejected(HostFull), got {other:?}"),
    }
    assert_eq!(host.player_count(), 9);
    assert_eq!(host.counters().rejected_full, 1);
    assert!(host.log().contains("rejected: host full"));
    assert!(wait_host_released(&mut host, &mut extra, &start, |h| {
        h.pending_count() == 0
    }));
    // The host keeps serving after the rejection.
    host.service(now_ms(&start)).expect("host still alive");
    for client in clients.iter_mut().flatten() {
        client.service(now_ms(&start)).expect("clients alive");
    }
    assert_eq!(host.player_count(), 9);
}

#[test]
fn pending_handshake_uses_the_transient_slot_and_times_out() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let mut transport = Transport::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("raw bind");
    transport.connect(connect_addr(&host)).expect("raw connect");

    let pending = wait_until(TEST_TIMEOUT, || {
        let now = now_ms(&start);
        host.service(now).expect("host service");
        let _ = transport.service().expect("raw service");
        host.pending_count() == 1
    });
    assert!(
        pending,
        "host must see the connecting peer; log: {:?}",
        host.log()
    );
    // A pending handshake occupies the transient slot, never a player slot.
    assert_eq!(host.player_count(), 0);
    assert_eq!(host.remote_player(1), None);
    assert_eq!(TRANSIENT_PEER_SLOTS, 1);

    host.service(now_ms(&start) + HANDSHAKE_TIMEOUT_MS + 1)
        .expect("host timeout sweep");
    assert_eq!(host.pending_count(), 0);
    assert_eq!(host.counters().timed_out, 1);
    assert_eq!(host.player_count(), 0);
    assert!(host.log().contains("handshake timeout"));
}

#[test]
fn client_connect_and_handshake_timeouts_are_driven_by_the_caller_clock() {
    // Connect timeout: the host never services its socket.
    let mut silent_host = HostSession::on_port(token(), 0).expect("host");
    let mut client =
        ClientSession::connect(token(), "Ada", 1, connect_addr(&silent_host), 0).expect("client");
    client.service(10).expect("client service");
    assert!(matches!(client.state(), ClientState::Connecting { .. }));
    client
        .service(HANDSHAKE_TIMEOUT_MS + 1)
        .expect("client timeout sweep");
    assert_eq!(client.state(), ClientState::TimedOut);
    assert!(client.log().contains("connect timeout"));

    // Handshake timeout: the peer connects but never receives a reply.
    let mut raw_server =
        Transport::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("raw server bind");
    let server_addr = raw_server.local_addr();
    let raw_start = Instant::now();
    let mut client = ClientSession::connect(token(), "Ada", 1, server_addr, 0).expect("client");
    let handshaking = wait_until(TEST_TIMEOUT, || {
        let now = now_ms(&raw_start);
        let _ = raw_server.service().expect("raw server service");
        client.service(now).expect("client service");
        matches!(client.state(), ClientState::Handshaking { .. })
    });
    assert!(
        handshaking,
        "client must reach Handshaking; log: {:?}",
        client.log()
    );
    let deadline_ms = match client.state() {
        ClientState::Handshaking { deadline_ms } => deadline_ms,
        other => panic!("expected Handshaking, got {other:?}"),
    };
    client.service(deadline_ms).expect("client timeout sweep");
    assert_eq!(client.state(), ClientState::TimedOut);
    assert!(client.log().contains("handshake timeout"));
    silent_host.service(0).expect("silent host still valid");
}

#[test]
fn disconnecting_releases_the_peer_and_its_slot() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let mut client = start_client(&mut host, token(), "Ada", 3, &start);
    assert!(wait_client_done(&mut host, &mut client, &start));
    assert_eq!(host.player_count(), 1);
    assert!(host.remote_player(3).is_some());

    client
        .disconnect(now_ms(&start))
        .expect("disconnect request");
    let released = wait_until(TEST_TIMEOUT, || {
        pump(&mut host, &mut client, &start);
        host.player_count() == 0 && matches!(client.state(), ClientState::Disconnected)
    });
    assert!(released, "disconnect must release peer and slot");
    assert_eq!(host.remote_player(3), None);
    assert_eq!(host.pending_count(), 0);
    assert!(host.counters().disconnected >= 1);
    assert!(host.log().contains("slot released"));
    assert!(client.log().contains("resource released"));
}

#[test]
fn service_call_does_not_block_the_frame() {
    let start = Instant::now();
    let mut host = HostSession::on_port(token(), 0).expect("host");
    let mut client = start_client(&mut host, token(), "Ada", 1, &start);
    assert!(wait_client_done(&mut host, &mut client, &start));

    let calls = 500_u32;
    let begin = Instant::now();
    for _ in 0..calls {
        let now = now_ms(&start);
        host.service(now).expect("host service");
        client.service(now).expect("client service");
    }
    let elapsed = begin.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "{calls} idle service calls took {elapsed:?}; the call must never block"
    );
}
