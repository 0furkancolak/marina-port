//! Asks `lsof` for sockets and for the processes behind them.

mod directories;
mod fields;
mod sockets;

use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::connections::Connection;
use crate::error::Error;
use crate::listener::{Listener, Protocol, Query, distinct_owners};
use crate::platform::LSOF;
use crate::process::{self, Limits, Output};
use crate::text::printable;

const LIMITS: Limits = Limits { timeout: Duration::from_secs(5), max_output_bytes: 4 * 1024 * 1024 };

const COMMON_ARGUMENTS: [&str; 4] = [
    "-nP", // numeric addresses and ports, so no DNS lookups
    "-w",  // no warnings about unreadable file systems
    "+c",  // full command names instead of the first nine characters
    "0",
];

/// PID, command, user, file, name and TCP state.
const SOCKET_FIELDS: &str = "-FpcLfnT";

/// PID, file, file type and name.
const DIRECTORY_FIELDS: &str = "-Fpftn";

/// `lsof` also exits with 1 when nothing matched.
const EXIT_NO_MATCH: i32 = 1;

const MAX_MESSAGE_CHARS: usize = 300;

pub fn scan(query: &Query) -> Result<Vec<Listener>, Error> {
    scan_unless_stopped(query, &AtomicBool::new(false))
}

/// Gives up and ends `lsof` as soon as `stop` becomes true.
pub fn scan_unless_stopped(query: &Query, stop: &AtomicBool) -> Result<Vec<Listener>, Error> {
    let selection: &[&str] = match query.protocol {
        Protocol::Tcp => &["-iTCP", "-sTCP:LISTEN", SOCKET_FIELDS],
        Protocol::Udp => &["-iUDP", SOCKET_FIELDS],
    };
    let mut listeners = sockets::parse_listeners(&run(selection, stop)?, query.protocol)?;
    listeners.retain(|listener| query.accepts(listener));
    Ok(listeners)
}

/// Sockets of the queried protocol that are connected to a remote end.
pub fn scan_connections(query: &Query) -> Result<Vec<Connection>, Error> {
    let selection: &[&str] = match query.protocol {
        Protocol::Tcp => &["-iTCP", "-sTCP:^LISTEN", SOCKET_FIELDS],
        Protocol::Udp => &["-iUDP", SOCKET_FIELDS],
    };
    let mut connections = sockets::parse_connections(&run(selection, &AtomicBool::new(false))?)?;
    connections.retain(|connection| connection.matches(query));
    Ok(connections)
}

/// Fills in the working directories. Those of other users stay unknown without `sudo`.
pub fn add_directories(listeners: &mut [Listener], stop: &AtomicBool) -> Result<(), Error> {
    if listeners.is_empty() {
        // Without a PID list `lsof` would describe every process.
        return Ok(());
    }
    let pids: Vec<_> = distinct_owners(listeners).iter().map(|owner| owner.pid.to_string()).collect();
    let output = run(&["-a", "-dcwd", "-p", &pids.join(","), DIRECTORY_FIELDS], stop)?;
    let directories = directories::parse(&output)?;
    for listener in listeners {
        listener.directory = directories.get(&listener.owner.pid).cloned();
    }
    Ok(())
}

fn run(selection: &[&str], stop: &AtomicBool) -> Result<String, Error> {
    let output = process::run(Command::new(LSOF).args(COMMON_ARGUMENTS).args(selection), &LIMITS, stop)?;
    check_status(&output)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn check_status(output: &Output) -> Result<(), Error> {
    let nothing_matched = output.status.code() == Some(EXIT_NO_MATCH) && output.stderr.is_empty();
    if output.status.success() || nothing_matched {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    let message = printable(message.trim()).chars().take(MAX_MESSAGE_CHARS).collect::<String>();
    Err(Error::LsofFailed(if message.is_empty() { output.status.to_string() } else { message }))
}
