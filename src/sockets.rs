//! Which sockets are open and which processes they belong to.

use std::sync::atomic::AtomicBool;

use crate::connections::Connection;
use crate::error::Error;
#[cfg(windows)]
use crate::ip_tables as system;
use crate::listener::{Listener, Query};
#[cfg(unix)]
use crate::lsof as system;

pub use system::add_directories;

pub fn scan(query: &Query) -> Result<Vec<Listener>, Error> {
    scan_unless_stopped(query, &AtomicBool::new(false))
}

/// Gives up as soon as `stop` becomes true.
pub fn scan_unless_stopped(query: &Query, stop: &AtomicBool) -> Result<Vec<Listener>, Error> {
    let mut listeners = system::listeners(query.protocol, stop)?;
    listeners.retain(|listener| query.accepts(listener));
    Ok(listeners)
}

/// Sockets of the queried protocol that are connected to a remote end.
pub fn scan_connections(query: &Query) -> Result<Vec<Connection>, Error> {
    let mut connections = system::connections(query.protocol)?;
    connections.retain(|connection| connection.matches(query));
    Ok(connections)
}

/// Orders by port, PID and address, without duplicates.
pub fn put_listeners_in_order(listeners: &mut Vec<Listener>) {
    listeners.sort_by(|a, b| (a.port, a.owner.pid, &a.address).cmp(&(b.port, b.owner.pid, &b.address)));
    listeners.dedup();
}

/// Orders by local end, remote end and PID, without duplicates.
pub fn put_connections_in_order(connections: &mut Vec<Connection>) {
    connections.sort_by(|a, b| (&a.local, &a.remote, a.owner.pid).cmp(&(&b.local, &b.remote, b.owner.pid)));
    connections.dedup();
}
