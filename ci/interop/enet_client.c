/* Copyright (c) 2026 OpenStrike Project
 * enet_client.c is part of OpenStrike.
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 *
 * Interoperability client of task 13a-4 (H-16). It is built only inside the
 * `net-interop` CI job from the pinned C ENet 1.3.18 source, acts as the client
 * of the Rust host (`crates/openstrike-net/tests/interop.rs`) and is never
 * shipped with the game.
 *
 * Usage: enet_client <host-ipv4> <port>
 *
 * Flow: connect with 2 channels, send one reliable `PKT_EVENTO` (8 B) on
 * channel 0 and one unreliable sequenced `PKT_INPUT` (18 B) on channel 1,
 * expect the exact `PKT_EVENTO` (8 B) and `PKT_SNAPSHOT` (15 B) replies on the
 * same channels, then disconnect cleanly. Exit code 0 on success.
 */

#include <enet/enet.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

/* The Rust host (tests/interop.rs) uses the same byte arrays. */
static const unsigned char RELIABLE_FROM_C[8] = {
    0x07, 0x10, 0x00, 0x78, 0x56, 0x34, 0x12, 0x01};
static const unsigned char REALTIME_FROM_C[18] = {
    0x02, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88,
    0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x01, 0x02};
static const unsigned char RELIABLE_REPLY[8] = {
    0x07, 0xAA, 0x55, 0x01, 0x02, 0x03, 0x04, 0x09};
static const unsigned char REALTIME_REPLY[15] = {
    0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00};

static int fail(const char *message) {
    fprintf(stderr, "enet_client: FAIL: %s\n", message);
    return 1;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: %s <host-ipv4> <port>\n", argv[0]);
        return 2;
    }
    long port_value = strtol(argv[2], NULL, 10);
    if (port_value <= 0 || port_value > 65535) {
        return fail("invalid port");
    }

    if (enet_initialize() != 0) {
        return fail("enet_initialize");
    }
    atexit(enet_deinitialize);

    ENetHost *client = enet_host_create(NULL, 1, 2, 0, 0);
    if (client == NULL) {
        return fail("enet_host_create");
    }

    ENetAddress address;
    memset(&address, 0, sizeof(address));
    if (enet_address_set_host_ip(&address, argv[1]) != 0) {
        enet_host_destroy(client);
        return fail("enet_address_set_host_ip");
    }
    address.port = (enet_uint16)port_value;

    ENetPeer *peer = enet_host_connect(client, &address, 2, 0);
    if (peer == NULL) {
        enet_host_destroy(client);
        return fail("enet_host_connect");
    }

    int connected = 0;
    int got_reliable = 0;
    int got_realtime = 0;
    int disconnected = 0;
    int exit_code = 0;
    time_t deadline = time(NULL) + 15;

    while (time(NULL) <= deadline && exit_code == 0) {
        ENetEvent event;
        int serviced = enet_host_service(client, &event, 50);
        if (serviced < 0) {
            exit_code = fail("enet_host_service error");
            break;
        }
        if (serviced == 0) {
            continue;
        }
        switch (event.type) {
        case ENET_EVENT_TYPE_CONNECT:
            connected = 1;
            if (enet_peer_send(peer, 0,
                    enet_packet_create(RELIABLE_FROM_C,
                                       sizeof(RELIABLE_FROM_C),
                                       ENET_PACKET_FLAG_RELIABLE)) != 0) {
                exit_code = fail("send reliable channel 0");
                break;
            }
            if (enet_peer_send(peer, 1,
                    enet_packet_create(REALTIME_FROM_C,
                                       sizeof(REALTIME_FROM_C), 0)) != 0) {
                exit_code = fail("send realtime channel 1");
                break;
            }
            enet_host_flush(client);
            break;
        case ENET_EVENT_TYPE_RECEIVE:
            if (event.channelID == 0) {
                if (got_reliable) {
                    exit_code = fail("duplicate channel 0 reply");
                } else if (event.packet->dataLength != sizeof(RELIABLE_REPLY) ||
                           memcmp(event.packet->data, RELIABLE_REPLY,
                                  sizeof(RELIABLE_REPLY)) != 0) {
                    exit_code = fail("channel 0 reply mismatch");
                } else {
                    got_reliable = 1;
                }
            } else if (event.channelID == 1) {
                if (got_realtime) {
                    exit_code = fail("duplicate channel 1 reply");
                } else if (event.packet->dataLength != sizeof(REALTIME_REPLY) ||
                           memcmp(event.packet->data, REALTIME_REPLY,
                                  sizeof(REALTIME_REPLY)) != 0) {
                    exit_code = fail("channel 1 reply mismatch");
                } else {
                    got_realtime = 1;
                }
            } else {
                exit_code = fail("unexpected channel");
            }
            enet_packet_destroy(event.packet);
            if (exit_code == 0 && got_reliable && got_realtime) {
                enet_peer_disconnect(peer, 0);
            }
            break;
        case ENET_EVENT_TYPE_DISCONNECT:
            if (!connected || !got_reliable || !got_realtime) {
                exit_code = fail("disconnected before exchanging both channels");
            } else {
                disconnected = 1;
            }
            break;
        default:
            break;
        }
        if (disconnected) {
            break;
        }
    }

    if (exit_code == 0) {
        if (!connected) {
            exit_code = fail("connection timeout");
        } else if (!got_reliable || !got_realtime) {
            exit_code = fail("missing reply on a channel");
        } else if (!disconnected) {
            exit_code = fail("clean disconnect not observed");
        }
    }
    if (exit_code != 0 && peer != NULL) {
        enet_peer_reset(peer);
    }
    enet_host_destroy(client);
    if (exit_code == 0) {
        printf("enet_client: OK\n");
    }
    return exit_code;
}
