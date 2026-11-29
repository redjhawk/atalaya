//! The command connection: `GET /ws/{device}` on the device API, a WebSocket
//! over which the server pushes commands and the device sends acks.
//!
//! Stub: the connection is not implemented yet.

use std::time::Duration;

/// Keep-alive timing of a command connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeepAlive {
    pub ping_every: Duration,
    pub silence_limit: Duration,
}

/// The open command connections of one server, at most one per device.
#[derive(Clone)]
pub struct Connections {
    _keep_alive: KeepAlive,
}

impl Connections {
    pub fn new(keep_alive: KeepAlive) -> Self {
        Self {
            _keep_alive: keep_alive,
        }
    }

    /// Closes every open connection, refuses new ones, and waits until all
    /// have ended or 1 s has passed.
    pub async fn close_all(&self) {}
}
