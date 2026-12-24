// Copyright (c) 2026 OpenStrike Project
// mod.rs is part of OpenStrike.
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

//! Network wire types shared by the host and the clients.
//!
//! The first module is [`protocol`](crate::net::protocol): the explicit
//! little-endian codec of the base packets (`04_REFERENCIA_C99.md` §10).
//! [`wire`](crate::net::wire) holds the bounds-checked `Reader`/`Writer` pair
//! and [`WireError`](crate::net::wire::WireError).

pub mod client_input;
pub mod events;
pub mod input_queue;
pub mod interpolate;
pub mod predict;
pub mod protocol;
pub mod reconcile;
pub mod remote;
pub mod session;
pub mod snapshot;
pub mod validate;
pub mod wire;

pub use client_input::{ClientInput, ClientInputError, InputClock, LocalInput, INPUT_HISTORY_LEN};
pub use events::{
    payload_len, Event, EventCounters, EventError, EventPayload, EventReject, EventSeq,
    EventWindows, EVENT_TICK_WINDOW, EVENT_WINDOW,
};
pub use input_queue::{
    AppliedInput, InputCounters, InputQueues, InputReject, INPUT_MAX_AHEAD, INPUT_QUEUE_CAPACITY,
    INPUT_RATE_MAX, INPUT_RATE_WINDOW_TICKS, INPUT_REPEAT_TICKS,
};
pub use interpolate::{
    interpolate_angle_deg, interpolate_at, interpolate_between, interpolate_position,
    InterpolatedPose, RemoteRenderClock, RenderTick, REMOTE_RENDER_DELAY_MS,
    REMOTE_RENDER_DELAY_TICKS,
};
pub use predict::{
    phys_input_from_cmd, Prediction, PredictionEntry, PredictionError, PREDICTION_HISTORY_LEN,
};
pub use reconcile::{
    decide, ReconcileAction, ReconcileCounters, ReconcileDecision, ReconcileOutcome, Reconciler,
    RECONCILE_THRESHOLD,
};
pub use remote::{RemotePlayer, RemoteSnapshot, REMOTE_SNAPSHOT_CAPACITY, REMOTE_UNSTABLE_MS};
pub use session::{
    Session, SessionError, SessionEvent, SessionEventKind, SessionPlayer, HOST_SLOT, MAX_PLAYERS,
    REMOTE_PLAYER_SLOTS, SESSION_EVENT_CAPACITY,
};
pub use snapshot::{
    build_snapshot, HistoryEntry, PlayerState, Snapshot, SnapshotError, SnapshotHeader,
    SnapshotHistory, SnapshotPhase, SnapshotScheduler, SNAPSHOT_HISTORY_TICKS,
    SNAPSHOT_PERIOD_UNITS, SNAPSHOT_RATE_HZ, SNAPSHOT_TICK_UNITS,
};
pub use validate::{
    buy_item_from_id, buy_item_id, check_buy, check_defuse, check_fire, check_grenade,
    check_plant, check_radio, check_reload, check_switch, defuse_time_ticks, event_type_index,
    fire_interval_ticks, radio_message_valid, Correction, HostView, PlayerView, ReasonLog,
    ReasonLogEntry, RejectReason, ValidationCounters, ValidationOutcome, Validator,
    BUY_EQUIPMENT_ID_BASE, BUY_ITEM_COUNT, BUY_MAX_QUANTITY, DEFUSE_RANGE, EVENT_RATE_MAX,
    EVENT_RATE_WINDOW, EVENT_RATE_WINDOW_TICKS, EVENT_TYPE_COUNT, FIRE_MODE_MAX,
    GRENADE_PER_ROUND_LIMIT, GRENADE_THROW_TICKS, RADIO_MESSAGE_COUNT, RADIO_RATE_WINDOW_TICKS,
    REASON_LOG_CAPACITY,
};
