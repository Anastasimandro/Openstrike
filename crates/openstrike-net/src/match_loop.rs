// Copyright (c) 2026 OpenStrike Project
// match_loop.rs is part of OpenStrike.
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

//! Host and client match runtimes of `13e-1`.
//!
//! [`HostMatch`] owns the listening handshake through [`SessionGlue`] and the
//! authoritative 64 Hz state of up to [`MAX_PLAYERS`] slots. [`ClientMatch`]
//! owns the client handshake, the 30 Hz [`ClientInput`] sender, the local
//! [`Reconciler`] and the per-slot [`RemotePlayer`] state.
//!
//! Every per-tick and per-frame path uses fixed arrays and the core net states;
//! it allocates nothing except the accepted-send allocations inside
//! `rusty_enet` (D-22). The session token is never logged.

use core::array::from_fn;
use core::fmt;

use openstrike_core::game::{Bomb, Economy, Health, RoundPhase, Team};
use openstrike_core::hud_state::HudState;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::net::client_input::{ClientInput, LocalInput};
use openstrike_core::net::events::{Event, EventCounters, EventPayload, EventSeq, EventWindows};
use openstrike_core::net::input_queue::{InputCounters, InputQueues};
use openstrike_core::net::predict::phys_input_from_cmd;
use openstrike_core::net::protocol::{
    encode_pitch_x100, encode_yaw_x100, InputCmd, PacketType, Token, INPUT_PACKET_LEN,
    SNAPSHOT_FLAG_CROUCHED, SNAPSHOT_FLAG_ON_GROUND, SNAPSHOT_FLAG_WALKING, SNAPSHOT_MAX_LEN,
};
use openstrike_core::net::reconcile::{ReconcileCounters, ReconcileOutcome, Reconciler};
use openstrike_core::net::remote::{RemotePlayer, RemoteSnapshot};
use openstrike_core::net::session::{
    SessionEvent, HOST_SLOT, MAX_PLAYERS, REMOTE_PLAYER_SLOTS, SESSION_EVENT_CAPACITY,
};
use openstrike_core::net::snapshot::{
    build_snapshot, PlayerState, Snapshot, SnapshotHeader, SnapshotHistory, SnapshotPhase,
    SnapshotScheduler,
};
use openstrike_core::net::validate::{
    fire_interval_ticks, HostView, PlayerView, ReasonLog, ValidationCounters, Validator,
};
use openstrike_core::physics::{Broadphase, PhysPlayer};
use openstrike_core::types::TICK_DT;
use openstrike_core::weapons::inventory::Inventory;
use openstrike_core::weapons::inventory::Slot;
use openstrike_core::weapons::recoil::Recoil;
use openstrike_core::weapons::shot::{
    apply_hit, fire, rewind_ticks, PositionTrail, Shooter, RESPAWN_TICKS,
};
use openstrike_core::weapons::table::{weapon_data, WeaponCategory, WeaponId};
use openstrike_core::weapons::PlayerBox;
use std::net::SocketAddr;

use crate::handshake::{
    ClientSession, ClientState, ConnectionLog, HandshakeError, HostSession, MatchPacket,
};
use crate::session_glue::{GlueError, SessionGlue};
use crate::transport::TransportError;

/// Number of own `PKT_EVENTO` sequence entries kept for echo matching.
pub const SENT_EVENT_SLOTS: usize = 64;

/// Client input sub-step of one 64 Hz tick in microseconds (`1_000_000 / 64`).
pub const TICK_US: u64 = 15_625;

/// Why the match runtime stopped or could not be created.
#[derive(Debug)]
pub enum MatchError {
    /// The session glue or handshake failed.
    Glue(GlueError),
    /// A transport service call failed.
    Transport(TransportError),
}

impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Glue(err) => write!(f, "match glue error: {err}"),
            Self::Transport(err) => write!(f, "match transport error: {err}"),
        }
    }
}

impl std::error::Error for MatchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Glue(err) => Some(err),
            Self::Transport(err) => Some(err),
        }
    }
}

impl From<GlueError> for MatchError {
    fn from(err: GlueError) -> Self {
        Self::Glue(err)
    }
}

impl From<TransportError> for MatchError {
    fn from(err: TransportError) -> Self {
        Self::Transport(err)
    }
}

/// Placeholder demo loadout of the V-01 slice, matching the app's offline one.
///
/// TUNING placeholder until the economy of `10b`: AK-47 primary, Glock-18
/// secondary and the knife. No value of `06_REFERENCIA_GAME.md` changes.
#[must_use]
pub fn starting_loadout() -> Inventory {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    let _ = inventory.equip(Slot::Knife, WeaponId::Knife);
    inventory
}

/// Default spawn of the first remote client on a map (team T when defined).
#[must_use]
pub fn default_client_spawn(map: &Map) -> Vec3 {
    if map.spawn_t_count > 0 {
        map.spawn_t(0)
    } else {
        map.spawn_ct(0)
    }
}

/// Builds the 17 B command from a local sample at `tick`.
#[must_use]
pub fn input_cmd_from_local(tick: u32, sample: LocalInput) -> InputCmd {
    InputCmd {
        tick,
        wish_x: sample.wish_x,
        wish_z: sample.wish_z,
        yaw: encode_yaw_x100(sample.yaw_degrees),
        pitch: encode_pitch_x100(sample.pitch_degrees),
        flags: sample.flags,
    }
}

/// Applies the accepted V-01 effects of one event to `inventory`.
///
/// Only fire, reload and switch have a V-01 effect; the other accepted event
/// types are broadcast without touching the inventory.
fn apply_event_effect(inventory: &mut Inventory, event: &Event) -> bool {
    match event.payload {
        EventPayload::Fire { .. } => inventory.consume_round(),
        EventPayload::Reload => inventory.start_reload(),
        EventPayload::Switch { slot } => {
            Slot::from_index(usize::from(slot)).is_some_and(|slot| inventory.request_switch(slot))
        }
        _ => true,
    }
}

/// Removes movement and actions from the command of a dead player.
fn still(cmd: &mut InputCmd) {
    cmd.wish_x = 0.0;
    cmd.wish_z = 0.0;
    cmd.flags = 0;
}

/// Next owned slot in the cycle order (mouse wheel), or `None` when empty.
#[must_use]
pub fn cycle_target(inventory: &Inventory, forward: bool) -> Option<Slot> {
    if inventory.owned_count() == 0 {
        return None;
    }
    let start = inventory.active_slot().map_or(0, Slot::index);
    for step in 1..=Slot::COUNT {
        let index = if forward {
            (start + step) % Slot::COUNT
        } else {
            (start + Slot::COUNT - step) % Slot::COUNT
        };
        if let Some(slot) = Slot::from_index(index) {
            if inventory.owns(slot) {
                return Some(slot);
            }
        }
    }
    None
}

/// Fills the HUD weapon, ammo, health and economy fields of one player.
fn write_player_hud(
    inventory: &Inventory,
    health: Health,
    economy: &Economy,
    crouched: bool,
    hud: &mut HudState,
) {
    health.write_hud(hud);
    economy.write_hud(hud);
    inventory.write_hud(hud);
    hud.crouched = crouched;
}

/// One authoritative host slot (copyable, fixed size).
#[derive(Clone, Copy)]
struct HostSlot {
    active: bool,
    player: PhysPlayer,
    inventory: Inventory,
    health: Health,
    economy: Economy,
    team: Team,
    jump_held: bool,
    last_input_tick: u32,
    yaw: i16,
    pitch: i16,
    spawn: Vec3,
    recoil: Recoil,
    dead_ticks: u32,
    /// Weapon of a shot accepted and not traced yet.
    pending_shot: Option<WeaponId>,
    /// Past positions, to judge remote shots as their shooter saw them.
    trail: PositionTrail,
}

impl HostSlot {
    fn empty() -> Self {
        Self {
            active: false,
            player: PhysPlayer::default(),
            inventory: Inventory::new(),
            health: Health::new(),
            economy: Economy::new(),
            team: Team::Ct,
            jump_held: false,
            last_input_tick: 0,
            yaw: 0,
            pitch: 0,
            spawn: Vec3::ZERO,
            recoil: Recoil::default(),
            dead_ticks: 0,
            pending_shot: None,
            trail: PositionTrail::new(),
        }
    }

    /// Advances the recoil recovery and, for a dead player, the respawn timer.
    fn tick_life(&mut self) {
        self.recoil.tick();
        if self.health.is_alive() {
            return;
        }
        self.dead_ticks += 1;
        if self.dead_ticks >= RESPAWN_TICKS {
            self.dead_ticks = 0;
            self.trail.clear();
            self.health = Health::new();
            self.inventory = starting_loadout();
            self.player = PhysPlayer::at(self.spawn);
            self.player.on_ground = true;
        }
    }
}

/// Authoritative host match runtime.
pub struct HostMatch {
    glue: SessionGlue,
    host_tick: u32,
    inputs: InputQueues,
    snapshots: SnapshotHistory,
    scheduler: SnapshotScheduler,
    validator: Validator,
    windows: EventWindows,
    slots: [HostSlot; MAX_PLAYERS],
    remotes: [RemotePlayer; MAX_PLAYERS],
    local_seq: EventSeq,
    force_snapshot: bool,
    announcements: [SessionEvent; SESSION_EVENT_CAPACITY],
    ann_head: usize,
    ann_len: usize,
    snapshot_discards: u32,
    /// Ticks until the host player may fire again.
    local_fire_cooldown: u32,
    /// A shot of the host player hurt someone and the app has not read it yet.
    local_hit: Option<bool>,
}

impl HostMatch {
    /// Creates a host on UDP `port` and mirrors the host player in slot 0.
    ///
    /// # Errors
    ///
    /// Forwards the construction errors of [`SessionGlue::on_port`].
    pub fn on_port(token: Token, port: u16, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        let glue = SessionGlue::on_port(token, port, map, host_name)?;
        Self::with_glue(glue, map)
    }

    /// Creates the match runtime around a host still listening on
    /// [`crate::transport::DEFAULT_PORT`].
    ///
    /// # Errors
    ///
    /// Forwards the construction errors of [`SessionGlue::new`].
    pub fn new(token: Token, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        let glue = SessionGlue::new(token, map, host_name)?;
        Self::with_glue(glue, map)
    }

    /// Takes over an already-bound [`HostSession`] from the menu (`12c`).
    ///
    /// # Errors
    ///
    /// Returns [`GlueError::Session`] when the host player cannot be created
    /// (invalid name or missing spawn).
    pub fn from_host(host: HostSession, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        let glue = SessionGlue::from_host(host, map, host_name)?;
        Self::with_glue(glue, map)
    }

    fn with_glue(glue: SessionGlue, map: &Map) -> Result<Self, GlueError> {
        let mut host = Self {
            glue,
            host_tick: 0,
            inputs: InputQueues::new(),
            snapshots: SnapshotHistory::new(),
            scheduler: SnapshotScheduler::new(),
            validator: Validator::new(),
            windows: EventWindows::new(),
            slots: from_fn(|_| HostSlot::empty()),
            remotes: from_fn(|_| RemotePlayer::new()),
            local_seq: EventSeq::new(),
            force_snapshot: false,
            announcements: [SessionEvent::default(); SESSION_EVENT_CAPACITY],
            ann_head: 0,
            ann_len: 0,
            snapshot_discards: 0,
            local_fire_cooldown: 0,
            local_hit: None,
        };
        host.sync_players(map)?;
        Ok(host)
    }

    /// Local UDP address the host listens on.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.glue.local_addr()
    }

    /// Current authoritative 64 Hz tick.
    #[must_use]
    pub const fn host_tick(&self) -> u32 {
        self.host_tick
    }

    /// Number of connected players, host included.
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.glue.session().player_count()
    }

    /// Handshake connection log (never contains the token).
    #[must_use]
    pub fn log(&self) -> &ConnectionLog {
        self.glue.host().log()
    }

    /// Borrows the underlying handshake host (log, counters, stats).
    #[must_use]
    pub fn host_session(&self) -> &HostSession {
        self.glue.host()
    }

    /// Pops the next join/leave announcement, oldest first.
    pub fn pop_announcement(&mut self) -> Option<SessionEvent> {
        if self.ann_len == 0 {
            return None;
        }
        let event = self.announcements[self.ann_head];
        self.ann_head = (self.ann_head + 1) % SESSION_EVENT_CAPACITY;
        self.ann_len -= 1;
        Some(event)
    }

    /// Number of queued join/leave announcements.
    #[must_use]
    pub const fn announcement_count(&self) -> usize {
        self.ann_len
    }

    /// Services the host handshake and match path once without blocking.
    ///
    /// Must be called once per frame outside the 64 Hz tick. Handshakes and
    /// session joins/leaves are mirrored before any packet is handled.
    ///
    /// # Errors
    ///
    /// Returns [`MatchError::Glue`] when the session refuses a join and
    /// [`MatchError::Transport`] when the socket fails.
    pub fn service(&mut self, now_ms: u64, map: &Map) -> Result<(), MatchError> {
        loop {
            let packet = self.glue.host_mut().poll_match(now_ms)?;
            self.sync_players(map)?;
            let Some(packet) = packet else {
                break;
            };
            self.handle_packet(packet, map);
        }
        self.drain_announcements();
        self.glue.host_mut().flush();
        for slot in 0..MAX_PLAYERS {
            if self.slots[slot].active && slot != usize::from(HOST_SLOT) {
                let _ = self.remotes[slot].advance_time(now_ms);
            }
        }
        #[cfg(feature = "net-stats")]
        self.glue.host_mut().sample_stats(now_ms);
        Ok(())
    }

    /// Runs one authoritative 64 Hz tick and the 20 Hz snapshot schedule.
    ///
    /// `local_input` is the host player's own sample; remote slots use their
    /// [`InputQueues`].
    pub fn tick(
        &mut self,
        map: &Map,
        broadphase: &Broadphase,
        now_ms: u64,
        local_input: LocalInput,
    ) {
        self.host_tick = self.host_tick.wrapping_add(1);
        let tick = self.host_tick;
        self.local_fire_cooldown = self.local_fire_cooldown.saturating_sub(1);

        if self.slots[usize::from(HOST_SLOT)].active {
            let mut cmd = input_cmd_from_local(tick, local_input);
            if !self.slots[usize::from(HOST_SLOT)].health.is_alive() {
                still(&mut cmd);
            }
            let slot = &mut self.slots[usize::from(HOST_SLOT)];
            slot.yaw = cmd.yaw;
            slot.pitch = cmd.pitch;
            let phys = phys_input_from_cmd(cmd, slot.jump_held);
            slot.jump_held = phys.jump_held;
            slot.player.tick(&phys, map, broadphase, TICK_DT);
            let _ = self.snapshots.record(
                HOST_SLOT,
                tick,
                self.slots[usize::from(HOST_SLOT)].player.pos,
                self.slots[usize::from(HOST_SLOT)].player.vel,
            );
            self.slots[usize::from(HOST_SLOT)].inventory.tick();
            self.slots[usize::from(HOST_SLOT)].tick_life();
        }

        for index in 1..MAX_PLAYERS {
            if !self.slots[index].active {
                continue;
            }
            let slot_id = u8::try_from(index).unwrap_or(u8::MAX);
            let applied = self.inputs.apply_tick(slot_id, tick);
            let mut cmd = applied.cmd;
            if !self.slots[index].health.is_alive() {
                still(&mut cmd);
            }
            let slot = &mut self.slots[index];
            slot.yaw = cmd.yaw;
            slot.pitch = cmd.pitch;
            let phys = phys_input_from_cmd(cmd, slot.jump_held);
            slot.jump_held = phys.jump_held;
            slot.player.tick(&phys, map, broadphase, TICK_DT);
            let last = self.inputs.last_input_tick(slot_id);
            slot.last_input_tick = last;
            if !applied.repeated && !applied.starved && cmd.tick != 0 {
                let _ = self.snapshots.record(
                    slot_id,
                    cmd.tick,
                    self.slots[index].player.pos,
                    self.slots[index].player.vel,
                );
            }
            self.slots[index].inventory.tick();
            self.slots[index].tick_life();
        }

        for slot in &mut self.slots {
            if slot.active && slot.health.is_alive() {
                slot.trail.push(slot.player.pos, slot.player.crouched);
            }
        }
        for index in 0..MAX_PLAYERS {
            self.resolve_shot(index, broadphase);
        }

        let mut states = [PlayerState::ZERO; MAX_PLAYERS];
        let mut count = 0_usize;
        for index in 0..MAX_PLAYERS {
            if !self.slots[index].active {
                continue;
            }
            let state = self.slot_state(index);
            states[count] = state;
            count += 1;
            if index != usize::from(HOST_SLOT) {
                let _ = self.remotes[index].record(tick, &state, now_ms);
            }
        }
        let due = self.scheduler.tick();
        let force = self.force_snapshot;
        self.force_snapshot = false;
        if due || force {
            self.send_snapshots(tick, &states, count);
        }
        self.glue.host_mut().flush();
        #[cfg(feature = "net-stats")]
        self.glue.host_mut().sample_stats(now_ms);
    }

    fn send_snapshots(&mut self, tick: u32, states: &[PlayerState; MAX_PLAYERS], count: usize) {
        for index in 1..=REMOTE_PLAYER_SLOTS {
            let Ok(slot_id) = u8::try_from(index) else {
                continue;
            };
            if !self.slots[index].active {
                continue;
            }
            let Some(remote) = self.glue.host().remote_player(slot_id) else {
                continue;
            };
            let header = SnapshotHeader {
                num_players: u8::try_from(count).unwrap_or(0),
                round: 1,
                server_tick: tick,
                phase: SnapshotPhase::from_round_phase(RoundPhase::Active),
                score_ct: 0,
                score_t: 0,
                last_input_tick: self.slots[index].last_input_tick,
            };
            let snapshot = match build_snapshot(header, &states[..count], &self.snapshots, slot_id)
            {
                Ok(snapshot) => snapshot,
                Err(_) => {
                    self.snapshot_discards = self.snapshot_discards.saturating_add(1);
                    continue;
                }
            };
            let mut bytes = [0_u8; SNAPSHOT_MAX_LEN];
            let len = match snapshot.encode_into(&mut bytes) {
                Ok(len) => len,
                Err(_) => {
                    self.snapshot_discards = self.snapshot_discards.saturating_add(1);
                    continue;
                }
            };
            if self
                .glue
                .host_mut()
                .send_realtime(remote.peer, PacketType::Snapshot, &bytes[..len])
                .is_err()
            {
                self.snapshot_discards = self.snapshot_discards.saturating_add(1);
            }
        }
    }

    fn sync_players(&mut self, map: &Map) -> Result<(), GlueError> {
        self.glue.sync_match(map)?;
        for index in 0..MAX_PLAYERS {
            let Ok(slot_id) = u8::try_from(index) else {
                continue;
            };
            let player = self.glue.session().player(slot_id).copied();
            match player {
                Some(player) => {
                    if !self.slots[index].active {
                        let mut phys = PhysPlayer::at(player.spawn());
                        phys.on_ground = true;
                        self.slots[index] = HostSlot {
                            active: true,
                            player: phys,
                            inventory: starting_loadout(),
                            health: Health::new(),
                            economy: Economy::new(),
                            team: player.team(),
                            jump_held: false,
                            last_input_tick: 0,
                            yaw: 0,
                            pitch: 0,
                            spawn: player.spawn(),
                            recoil: Recoil::new(self.host_tick, u32::from(slot_id)),
                            dead_ticks: 0,
                            pending_shot: None,
                            trail: PositionTrail::new(),
                        };
                    }
                }
                None => {
                    if self.slots[index].active {
                        self.slots[index] = HostSlot::empty();
                        self.remotes[index] = RemotePlayer::new();
                        if index != usize::from(HOST_SLOT) {
                            self.inputs.remove_player(slot_id);
                            self.snapshots.clear_slot(slot_id);
                            self.validator.remove_player(slot_id);
                            self.windows.remove_player(slot_id);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn drain_announcements(&mut self) {
        while let Some(event) = self.glue.pop_event() {
            if self.ann_len >= SESSION_EVENT_CAPACITY {
                // Drop the oldest announcement to keep the newest bounded.
                self.ann_head = (self.ann_head + 1) % SESSION_EVENT_CAPACITY;
                self.ann_len -= 1;
            }
            let tail = (self.ann_head + self.ann_len) % SESSION_EVENT_CAPACITY;
            self.announcements[tail] = event;
            self.ann_len += 1;
        }
    }

    fn slot_for_peer(&self, peer: crate::transport::PeerId) -> Option<u8> {
        let peer_id = u16::try_from(peer.0).ok()?;
        let player = self.glue.session().player_by_peer(peer_id)?;
        let slot = player.slot();
        if slot == HOST_SLOT || !self.slots.get(usize::from(slot))?.active {
            return None;
        }
        Some(slot)
    }

    fn handle_packet(&mut self, packet: MatchPacket, map: &Map) {
        match packet.kind {
            PacketType::Input => {
                if let Some(slot) = self.slot_for_peer(packet.peer) {
                    let _ = self
                        .inputs
                        .receive_packet(slot, packet.payload(), self.host_tick);
                }
            }
            PacketType::Event => {
                let Some(slot) = self.slot_for_peer(packet.peer) else {
                    return;
                };
                // `client_tick` is on the sender's clock, which starts when it
                // joins, so the age window is measured against the tick of its
                // last applied input and not against `host_tick`.
                let sender_tick = self.inputs.last_input_tick(slot);
                if let Ok(event) = self
                    .windows
                    .receive_packet(slot, packet.payload(), sender_tick)
                {
                    self.validate_and_apply_event(slot, event, map);
                }
            }
            _ => {}
        }
    }

    fn validate_and_apply_event(&mut self, slot: u8, event: Event, map: &Map) {
        let host = HostView::new(map, RoundPhase::Active, 1, Bomb::new());
        let player = self.player_view(slot);
        let outcome = self
            .validator
            .validate_event(self.host_tick, slot, &event, &host, &player);
        if outcome.is_accepted() {
            self.apply_accepted(slot, &event);
            self.broadcast_event(&event);
        } else {
            // `Correction::NextSnapshot`: make the next snapshot immediate.
            self.force_snapshot = true;
        }
    }

    fn player_view(&self, slot: u8) -> PlayerView {
        let entry = self
            .slots
            .get(usize::from(slot))
            .copied()
            .unwrap_or_else(HostSlot::empty);
        let mut view = PlayerView::new(entry.team);
        view.alive = entry.health.is_alive();
        view.pos = entry.player.pos;
        view.inventory = entry.inventory;
        view.economy = entry.economy;
        view
    }

    fn broadcast_event(&mut self, event: &Event) {
        let mut bytes = [0_u8; Event::MAX_SIZE];
        let Ok(len) = event.encode_into(&mut bytes) else {
            return;
        };
        for index in 1..=REMOTE_PLAYER_SLOTS {
            let Ok(slot_id) = u8::try_from(index) else {
                continue;
            };
            let Some(remote) = self.glue.host().remote_player(slot_id) else {
                continue;
            };
            let _ =
                self.glue
                    .host_mut()
                    .send_reliable(remote.peer, PacketType::Event, &bytes[..len]);
        }
        self.glue.host_mut().flush();
    }

    /// Submits a host-local fire action through the validator and inventory.
    ///
    /// Calls made before the weapon is ready again do nothing, so holding the
    /// trigger fires at the rate of the weapon and never uses the network slack.
    pub fn local_fire(&mut self, map: &Map) -> bool {
        if self.local_fire_cooldown > 0 {
            return false;
        }
        let Some(weapon) = self.slots[usize::from(HOST_SLOT)].inventory.active_weapon() else {
            return false;
        };
        let payload = EventPayload::Fire {
            weapon: u8::try_from(weapon.index()).unwrap_or(0),
            mode: 0,
        };
        let fired = self.local_event(map, payload);
        if fired {
            self.local_fire_cooldown = fire_interval_ticks(weapon);
        }
        fired
    }

    /// Reports, once, that a shot of the host player hurt someone; the value
    /// is `true` when it killed.
    pub fn take_local_hit(&mut self) -> Option<bool> {
        std::mem::take(&mut self.local_hit)
    }

    /// Submits a host-local reload action through the validator and inventory.
    pub fn local_reload(&mut self, map: &Map) -> bool {
        self.local_event(map, EventPayload::Reload)
    }

    /// Submits a host-local weapon switch through the validator and inventory.
    pub fn local_switch(&mut self, map: &Map, slot: Slot) -> bool {
        self.local_event(
            map,
            EventPayload::Switch {
                slot: u8::try_from(slot.index()).unwrap_or(u8::MAX),
            },
        )
    }

    /// Submits a host-local switch to the next owned slot (mouse wheel).
    pub fn local_cycle(&mut self, map: &Map, forward: bool) -> bool {
        let Some(slot) = self
            .local_inventory()
            .and_then(|inventory| cycle_target(&inventory, forward))
        else {
            return false;
        };
        self.local_switch(map, slot)
    }

    fn local_event(&mut self, map: &Map, payload: EventPayload) -> bool {
        if !self.slots[usize::from(HOST_SLOT)].active {
            return false;
        }
        let event = Event::new(self.local_seq.next_seq(), self.host_tick, payload);
        let host = HostView::new(map, RoundPhase::Active, 1, Bomb::new());
        let player = self.player_view(HOST_SLOT);
        let outcome =
            self.validator
                .validate_event(self.host_tick, HOST_SLOT, &event, &host, &player);
        if !outcome.is_accepted() {
            return false;
        }
        self.apply_accepted(HOST_SLOT, &event)
    }

    /// Applies an accepted event of `slot`; a shot also traces its bullet.
    fn apply_accepted(&mut self, slot: u8, event: &Event) -> bool {
        let Some(entry) = self.slots.get_mut(usize::from(slot)) else {
            return false;
        };
        let applied = apply_event_effect(&mut entry.inventory, event);
        if applied && matches!(event.payload, EventPayload::Fire { .. }) {
            // Traced in the next tick, which has the collision of the map.
            entry.pending_shot = entry.inventory.active_weapon();
        }
        applied
    }

    /// Traces the shot of `index` against the living players and hurts the one
    /// it reaches. For a remote shooter the others are put back where it saw
    /// them (lag compensation); the host player sees the present.
    fn resolve_shot(&mut self, index: usize, broadphase: &Broadphase) {
        let Some(weapon) = self.slots[index].pending_shot.take() else {
            return;
        };
        let rewind = match u8::try_from(index) {
            Ok(slot) if slot != HOST_SLOT => self
                .glue
                .host_mut()
                .round_trip_ms(slot)
                .map_or(0, rewind_ticks),
            _ => 0,
        };
        let mut targets = [PlayerBox::new(0, Vec3::ZERO, false); MAX_PLAYERS];
        let mut count = 0_usize;
        for (id, slot) in (0_u32..).zip(self.slots.iter()) {
            if slot.active && slot.health.is_alive() {
                let (pos, crouched) = slot
                    .trail
                    .ago(rewind)
                    .unwrap_or((slot.player.pos, slot.player.crouched));
                targets[count] = PlayerBox::new(id, pos, crouched);
                count += 1;
            }
        }
        let shooter = &mut self.slots[index];
        let body = shooter.player;
        let aim = Shooter {
            id: u32::try_from(index).unwrap_or(u32::MAX),
            eye: Vec3::new(body.pos.x, body.pos.y + body.view_height(), body.pos.z),
            yaw: f32::from(shooter.yaw) / 100.0,
            pitch: f32::from(shooter.pitch) / 100.0,
            speed: Vec3::new(body.vel.x, 0.0, body.vel.z).length(),
            airborne: !body.on_ground,
            crouched: body.crouched,
        };
        let Some(hit) = fire(
            weapon,
            &aim,
            &mut shooter.recoil,
            broadphase,
            &targets[..count],
        ) else {
            return;
        };
        if let Some(victim) = usize::try_from(hit.id)
            .ok()
            .and_then(|id| self.slots.get_mut(id))
        {
            let _ = apply_hit(&mut victim.health, weapon, &hit);
            if index == usize::from(HOST_SLOT) {
                self.local_hit = Some(!victim.health.is_alive());
            }
            // The new health reaches the clients without waiting for 20 Hz.
            self.force_snapshot = true;
        }
    }

    fn slot_state(&self, index: usize) -> PlayerState {
        let slot = &self.slots[index];
        let mut flags = 0_u8;
        if slot.player.crouched {
            flags |= SNAPSHOT_FLAG_CROUCHED;
        }
        if slot.player.on_ground {
            flags |= SNAPSHOT_FLAG_ON_GROUND;
        }
        if slot.player.walking {
            flags |= SNAPSHOT_FLAG_WALKING;
        }
        PlayerState {
            id: u8::try_from(index).unwrap_or(0),
            pos: slot.player.pos,
            vel: slot.player.vel,
            yaw: slot.yaw,
            pitch: slot.pitch,
            hp: slot.health.hp(),
            flags,
        }
    }

    /// Authoritative player of `slot` (0..9), or `None` when inactive.
    #[must_use]
    pub fn player(&self, slot: u8) -> Option<PhysPlayer> {
        let entry = self.slots.get(usize::from(slot))?;
        entry.active.then_some(entry.player)
    }

    /// Host-local authoritative player (slot 0).
    #[must_use]
    pub fn local_player(&self) -> Option<PhysPlayer> {
        self.player(HOST_SLOT)
    }

    /// Inventory of `slot`, or `None` when inactive.
    #[must_use]
    pub fn inventory(&self, slot: u8) -> Option<Inventory> {
        let entry = self.slots.get(usize::from(slot))?;
        entry.active.then_some(entry.inventory)
    }

    /// Host-local inventory (slot 0).
    #[must_use]
    pub fn local_inventory(&self) -> Option<Inventory> {
        self.inventory(HOST_SLOT)
    }

    /// Health of `slot`, or `None` when inactive.
    #[must_use]
    pub fn health(&self, slot: u8) -> Option<Health> {
        let entry = self.slots.get(usize::from(slot))?;
        entry.active.then_some(entry.health)
    }

    /// Last `InputCmd.tick` applied for `slot` (0 when none).
    #[must_use]
    pub fn last_input_tick(&self, slot: u8) -> u32 {
        self.inputs.last_input_tick(slot)
    }

    /// Input discard and starvation counters of `slot`.
    #[must_use]
    pub fn input_counters(&self, slot: u8) -> Option<InputCounters> {
        self.inputs.counters(slot)
    }

    /// Event deduplication counters of `slot`.
    #[must_use]
    pub fn event_counters(&self, slot: u8) -> Option<EventCounters> {
        self.windows.counters(slot)
    }

    /// Validation counters of `slot`.
    #[must_use]
    pub fn validation_counters(&self, slot: u8) -> Option<ValidationCounters> {
        self.validator.counters(slot)
    }

    /// Bounded reason log of the validator.
    #[must_use]
    pub fn reason_log(&self) -> &ReasonLog {
        self.validator.reason_log()
    }

    /// Latest recorded remote state of `slot`, if any.
    #[must_use]
    pub fn remote_snapshot(&self, slot: u8) -> Option<RemoteSnapshot> {
        if slot == HOST_SLOT {
            return None;
        }
        self.remotes.get(usize::from(slot))?.latest()
    }

    /// True while remote `slot` has been frozen/unstable for 500 ms.
    #[must_use]
    pub fn remote_unstable(&self, slot: u8) -> bool {
        self.remotes
            .get(usize::from(slot))
            .is_some_and(RemotePlayer::is_unstable)
    }

    /// Writes the HUD state of `slot` (health, money, weapon and ammo).
    pub fn write_hud(&self, slot: u8, hud: &mut HudState) {
        let Some(entry) = self
            .slots
            .get(usize::from(slot))
            .filter(|entry| entry.active)
        else {
            return;
        };
        write_player_hud(
            &entry.inventory,
            entry.health,
            &entry.economy,
            entry.player.crouched,
            hud,
        );
    }

    /// Writes the host-local HUD state (slot 0).
    pub fn write_local_hud(&self, hud: &mut HudState) {
        self.write_hud(HOST_SLOT, hud);
    }

    /// Snapshots discarded while encoding or sending.
    #[must_use]
    pub const fn snapshot_discards(&self) -> u32 {
        self.snapshot_discards
    }

    /// Transport counters when the `net-stats` feature is on.
    #[cfg(feature = "net-stats")]
    #[must_use]
    pub fn stats(&self) -> crate::stats::NetStats {
        self.glue.host().stats()
    }
}

/// Client match runtime.
pub struct ClientMatch {
    session: ClientSession,
    slot: Option<u8>,
    client_input: ClientInput,
    reconciler: Reconciler,
    local_inventory: Inventory,
    local_health: Health,
    local_economy: Economy,
    remotes: [RemotePlayer; MAX_PLAYERS],
    event_seq: EventSeq,
    windows: EventWindows,
    sent_events: [Option<Event>; SENT_EVENT_SLOTS],
    last_server_tick: Option<u32>,
    last_reconcile: Option<ReconcileOutcome>,
    snapshot_received: u32,
    snapshot_discarded: u32,
    event_received: u32,
    remote_events: u32,
    event_discarded: u32,
    send_errors: u32,
    input_errors: u32,
    fire_cooldown: u32,
}

impl ClientMatch {
    /// Connects a new client and prepares prediction around `spawn`.
    ///
    /// # Errors
    ///
    /// Forwards the connect errors of [`ClientSession::connect`].
    pub fn connect(
        token: Token,
        name: &str,
        requested_slot: u8,
        server_addr: SocketAddr,
        now_ms: u64,
        spawn: Vec3,
    ) -> Result<Self, HandshakeError> {
        let session = ClientSession::connect(token, name, requested_slot, server_addr, now_ms)?;
        Ok(Self::from_session_parts(session, spawn))
    }

    /// Takes over an accepted [`ClientSession`] from the menu (`12c`).
    #[must_use]
    pub fn from_session(session: ClientSession, spawn: Vec3) -> Self {
        Self::from_session_parts(session, spawn)
    }

    fn from_session_parts(session: ClientSession, spawn: Vec3) -> Self {
        let accepted = match session.state() {
            ClientState::Accepted { slot, .. } => Some(slot),
            _ => None,
        };
        let mut client_input = ClientInput::starting_at(1);
        client_input.set_connected(accepted.is_some());
        Self {
            session,
            slot: accepted,
            client_input,
            reconciler: Reconciler::at(spawn),
            local_inventory: starting_loadout(),
            local_health: Health::new(),
            local_economy: Economy::new(),
            remotes: from_fn(|_| RemotePlayer::new()),
            event_seq: EventSeq::new(),
            windows: EventWindows::new(),
            sent_events: [None; SENT_EVENT_SLOTS],
            last_server_tick: None,
            last_reconcile: None,
            snapshot_received: 0,
            snapshot_discarded: 0,
            event_received: 0,
            remote_events: 0,
            event_discarded: 0,
            send_errors: 0,
            input_errors: 0,
            fire_cooldown: 0,
        }
    }

    /// Current handshake state.
    #[must_use]
    pub const fn state(&self) -> ClientState {
        self.session.state()
    }

    /// Assigned slot once the host accepted the handshake.
    #[must_use]
    pub const fn slot(&self) -> Option<u8> {
        self.slot
    }

    /// Handshake connection log (never contains the token).
    #[must_use]
    pub fn log(&self) -> &ConnectionLog {
        self.session.log()
    }

    /// Borrows the underlying handshake client.
    #[must_use]
    pub fn session(&self) -> &ClientSession {
        &self.session
    }

    /// Services the client once without blocking and handles received packets.
    ///
    /// Must be called once per frame outside the 64 Hz tick.
    ///
    /// # Errors
    ///
    /// Returns [`MatchError::Transport`] when the socket fails.
    pub fn service(
        &mut self,
        now_ms: u64,
        map: &Map,
        broadphase: &Broadphase,
    ) -> Result<(), MatchError> {
        loop {
            let packet = self.session.poll_match(now_ms)?;
            self.update_connection();
            let Some(packet) = packet else {
                break;
            };
            self.handle_packet(packet, now_ms, map, broadphase);
        }
        self.session.flush();
        for remote in self.remotes.iter_mut().skip(1) {
            let _ = remote.advance_time(now_ms);
        }
        Ok(())
    }

    fn update_connection(&mut self) {
        let accepted = self.session.state();
        match accepted {
            ClientState::Accepted { slot, .. } => {
                if self.slot != Some(slot) {
                    self.slot = Some(slot);
                }
                self.client_input.set_connected(true);
            }
            ClientState::Rejected { .. } | ClientState::TimedOut | ClientState::Disconnected => {
                self.client_input.set_connected(false);
            }
            ClientState::Idle
            | ClientState::Connecting { .. }
            | ClientState::Handshaking { .. } => {
                self.client_input.set_connected(false);
            }
        }
    }

    fn handle_packet(
        &mut self,
        packet: MatchPacket,
        now_ms: u64,
        map: &Map,
        broadphase: &Broadphase,
    ) {
        let Some(slot) = self.slot else {
            return;
        };
        match packet.kind {
            PacketType::Snapshot => {
                self.handle_snapshot(packet.payload(), slot, now_ms, map, broadphase)
            }
            PacketType::Event => self.handle_event(packet.payload(), slot),
            _ => {}
        }
    }

    fn handle_snapshot(
        &mut self,
        payload: &[u8],
        slot: u8,
        now_ms: u64,
        map: &Map,
        broadphase: &Broadphase,
    ) {
        let snapshot = match Snapshot::decode(payload) {
            Ok(snapshot) => snapshot,
            Err(_) => {
                self.snapshot_discarded = self.snapshot_discarded.saturating_add(1);
                return;
            }
        };
        let tick = snapshot.header.server_tick;
        let newer = self
            .last_server_tick
            .is_none_or(|last| tick.wrapping_sub(last).cast_signed() > 0);
        if !newer {
            self.snapshot_discarded = self.snapshot_discarded.saturating_add(1);
            return;
        }
        self.last_server_tick = Some(tick);
        self.snapshot_received = self.snapshot_received.saturating_add(1);

        let count = usize::from(snapshot.header.num_players).min(MAX_PLAYERS);
        let mut local_state = None;
        for index in 0..count {
            if let Some(state) = snapshot.player(index).copied() {
                if state.id == slot {
                    local_state = Some(state);
                } else if let Some(remote) = self.remotes.get_mut(usize::from(state.id)) {
                    let _ = remote.record(tick, &state, now_ms);
                }
            }
        }
        if let Some(local) = local_state {
            self.sync_health(local.hp);
            let outcome = self
                .reconciler
                .reconcile(&snapshot.header, &local, map, broadphase);
            self.last_reconcile = Some(outcome);
        }
    }

    /// Follows the authoritative health; a dead player that comes back also
    /// gets the loadout the host gave it.
    fn sync_health(&mut self, hp: u8) {
        let current = self.local_health.hp();
        if hp > current {
            if !self.local_health.is_alive() {
                self.local_inventory = starting_loadout();
                self.fire_cooldown = 0;
            }
            self.local_health = Health::new();
        }
        let lost = self.local_health.hp().saturating_sub(hp);
        if lost > 0 {
            let _ = self.local_health.take_damage(u16::from(lost));
        }
    }

    fn handle_event(&mut self, payload: &[u8], slot: u8) {
        let event = match Event::decode(payload) {
            Ok(event) => event,
            Err(_) => {
                self.event_discarded = self.event_discarded.saturating_add(1);
                return;
            }
        };
        let index = usize::from(event.seq) % SENT_EVENT_SLOTS;
        let own = self.sent_events.get(index).copied().flatten() == Some(event);
        if own {
            if let Some(entry) = self.sent_events.get_mut(index) {
                *entry = None;
            }
            let tick = self.client_input.local_tick();
            let _ = self.windows.receive_event(slot, event, tick);
            let _ = apply_event_effect(&mut self.local_inventory, &event);
            self.event_received = self.event_received.saturating_add(1);
        } else {
            // The wire event has no origin slot; remote accepted events have
            // no local HUD effect in the V-01 slice.
            self.remote_events = self.remote_events.saturating_add(1);
        }
    }

    /// Runs one 64 Hz predicted tick and the 30 Hz input send schedule.
    ///
    /// `dt_us` is the real time since the previous tick in microseconds
    /// (`TICK_US` for a regular 64 Hz tick). Returns `true` when one
    /// `PKT_INPUT` packet was produced and queued on channel 1.
    pub fn tick(
        &mut self,
        map: &Map,
        broadphase: &Broadphase,
        dt_us: u64,
        sample: LocalInput,
    ) -> bool {
        if self.slot.is_none() || !self.client_input.is_connected() {
            return false;
        }
        let tick = self.client_input.local_tick();
        let mut cmd = input_cmd_from_local(tick, sample);
        let mut sample = sample;
        if !self.local_health.is_alive() {
            still(&mut cmd);
            sample.wish_x = 0.0;
            sample.wish_z = 0.0;
            sample.flags = 0;
        }
        let _ = self.reconciler.predict(cmd, map, broadphase);

        let mut wire = [0_u8; INPUT_PACKET_LEN];
        let mut sent = false;
        match self.client_input.poll(dt_us, sample, &mut wire) {
            Ok(Some(_cmd)) => {
                if self
                    .session
                    .send_realtime(PacketType::Input, &wire)
                    .is_err()
                {
                    self.send_errors = self.send_errors.saturating_add(1);
                } else {
                    sent = true;
                }
            }
            Ok(None) => {}
            Err(_err) => {
                self.input_errors = self.input_errors.saturating_add(1);
            }
        }
        self.local_inventory.tick();
        self.fire_cooldown = self.fire_cooldown.saturating_sub(1);
        self.client_input.advance_local_tick();
        self.session.flush();
        sent
    }

    /// Queues one reliable `PKT_EVENTO` on channel 0.
    pub fn send_event(&mut self, payload: EventPayload) -> bool {
        if self.slot.is_none() || !matches!(self.session.state(), ClientState::Accepted { .. }) {
            return false;
        }
        let seq = self.event_seq.next_seq();
        let event = Event::new(seq, self.client_input.local_tick(), payload);
        let mut wire = [0_u8; Event::MAX_SIZE];
        let len = match event.encode_into(&mut wire) {
            Ok(len) => len,
            Err(_) => {
                self.send_errors = self.send_errors.saturating_add(1);
                return false;
            }
        };
        if let Some(entry) = self
            .sent_events
            .get_mut(usize::from(seq) % SENT_EVENT_SLOTS)
        {
            *entry = Some(event);
        }
        if self
            .session
            .send_reliable(PacketType::Event, &wire[..len])
            .is_err()
        {
            self.send_errors = self.send_errors.saturating_add(1);
            return false;
        }
        self.session.flush();
        true
    }

    /// Sends a reliable fire event for the local weapon when it can fire.
    pub fn request_fire(&mut self) -> bool {
        if self.fire_cooldown > 0
            || !self.local_health.is_alive()
            || !self.local_inventory.can_fire()
        {
            return false;
        }
        let Some(weapon) = self.local_inventory.active_weapon() else {
            return false;
        };
        if weapon_data(weapon).category != WeaponCategory::Knife
            && self.local_inventory.magazine() == 0
        {
            return false;
        }
        let ok = self.send_event(EventPayload::Fire {
            weapon: u8::try_from(weapon.index()).unwrap_or(0),
            mode: 0,
        });
        if ok {
            self.fire_cooldown = fire_interval_ticks(weapon);
        }
        ok
    }

    /// Sends a reliable reload event when the local weapon can reload.
    pub fn request_reload(&mut self) -> bool {
        if !self.local_inventory.can_fire() {
            return false;
        }
        let Some(weapon) = self.local_inventory.active_weapon() else {
            return false;
        };
        let data = weapon_data(weapon);
        if data.magazine == 0
            || self.local_inventory.magazine() >= data.magazine
            || self.local_inventory.reserve() == 0
        {
            return false;
        }
        self.send_event(EventPayload::Reload)
    }

    /// Sends a reliable weapon switch event when the slot is a valid target.
    pub fn request_switch(&mut self, slot: Slot) -> bool {
        if !self.local_inventory.validate_switch(slot) || self.local_inventory.is_switching() {
            return false;
        }
        self.send_event(EventPayload::Switch {
            slot: u8::try_from(slot.index()).unwrap_or(u8::MAX),
        })
    }

    /// Sends a reliable switch to the next owned slot (mouse wheel).
    pub fn request_cycle(&mut self, forward: bool) -> bool {
        let Some(slot) = cycle_target(&self.local_inventory, forward) else {
            return false;
        };
        self.request_switch(slot)
    }

    /// Requests an orderly disconnect at `now_ms` and releases the connection.
    ///
    /// # Errors
    ///
    /// Forwards [`ClientSession::disconnect`].
    pub fn disconnect(&mut self, now_ms: u64) -> Result<(), TransportError> {
        self.client_input.set_connected(false);
        let result = self.session.disconnect(now_ms);
        self.session.flush();
        result
    }

    /// Local predicted/reconciled player state.
    #[must_use]
    pub fn local_player(&self) -> PhysPlayer {
        *self.reconciler.player()
    }

    /// Local predicted/reconciled position.
    #[must_use]
    pub fn local_pos(&self) -> Vec3 {
        self.reconciler.pos()
    }

    /// Local inventory (accepted events applied; fixed timers ticked at 64 Hz).
    #[must_use]
    pub fn local_inventory(&self) -> Inventory {
        self.local_inventory
    }

    /// Local health.
    #[must_use]
    pub const fn local_health(&self) -> Health {
        self.local_health
    }

    /// Current local tick of the client input sender.
    #[must_use]
    pub const fn local_tick(&self) -> u32 {
        self.client_input.local_tick()
    }

    /// Number of `PKT_INPUT` packets produced by the 30 Hz schedule.
    #[must_use]
    pub const fn input_sent_commands(&self) -> u32 {
        self.client_input.sent_commands()
    }

    /// Reconciliation counters of the local player.
    #[must_use]
    pub fn reconcile_counters(&self) -> ReconcileCounters {
        self.reconciler.counters()
    }

    /// Last reconciliation outcome, if a snapshot has been reconciled.
    #[must_use]
    pub const fn last_reconcile(&self) -> Option<ReconcileOutcome> {
        self.last_reconcile
    }

    /// Event deduplication counters of the local slot.
    #[must_use]
    pub fn event_counters(&self) -> Option<EventCounters> {
        self.slot.and_then(|slot| self.windows.counters(slot))
    }

    /// Latest recorded state of any slot other than the local one, if any.
    #[must_use]
    pub fn remote_snapshot(&self, slot: u8) -> Option<RemoteSnapshot> {
        if self.slot == Some(slot) {
            return None;
        }
        self.remotes.get(usize::from(slot))?.latest()
    }

    /// True while remote `slot` has been frozen/unstable for 500 ms.
    #[must_use]
    pub fn remote_unstable(&self, slot: u8) -> bool {
        self.remotes
            .get(usize::from(slot))
            .is_some_and(RemotePlayer::is_unstable)
    }

    /// Number of `PKT_SNAPSHOT` packets decoded.
    #[must_use]
    pub const fn snapshots_received(&self) -> u32 {
        self.snapshot_received
    }

    /// Number of snapshots discarded (decode, stale or unknown local slot).
    #[must_use]
    pub const fn snapshots_discarded(&self) -> u32 {
        self.snapshot_discarded
    }

    /// Number of accepted own events echoed by the host.
    #[must_use]
    pub const fn events_received(&self) -> u32 {
        self.event_received
    }

    /// Number of host-broadcast events of other players received.
    #[must_use]
    pub const fn remote_events_received(&self) -> u32 {
        self.remote_events
    }

    /// Number of malformed `PKT_EVENTO` packets discarded.
    #[must_use]
    pub const fn events_discarded(&self) -> u32 {
        self.event_discarded
    }

    /// Number of transport send or encode failures on the client path.
    #[must_use]
    pub const fn send_errors(&self) -> u32 {
        self.send_errors
    }

    /// Number of invalid local input samples refused by [`ClientInput`].
    #[must_use]
    pub const fn input_errors(&self) -> u32 {
        self.input_errors
    }

    /// Writes the local HUD state from the predicted player and inventory.
    pub fn write_local_hud(&self, hud: &mut HudState) {
        write_player_hud(
            &self.local_inventory,
            self.local_health,
            &self.local_economy,
            self.reconciler.player().crouched,
            hud,
        );
    }

    /// Transport counters when the `net-stats` feature is on.
    #[cfg(feature = "net-stats")]
    #[must_use]
    pub fn stats(&self) -> crate::stats::NetStats {
        self.session.stats()
    }
}
