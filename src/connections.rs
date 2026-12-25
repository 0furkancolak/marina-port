use std::fmt;
use std::io::{self, Write};

use crate::json::{self, Object, Value};
use crate::listener::{Owner, Protocol, Query};
use crate::ports::Ports;
use crate::table::{self, or_unknown};

#[cfg(test)]
mod tests;

const HEADERS: [&str; 5] = ["STATE", "PID", "PROCESS", "LOCAL", "REMOTE"];

/// One end of a connection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Peer {
    pub port: u16,
    pub address: String,
}

impl fmt::Display for Peer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.address, self.port)
    }
}

/// A socket that talks to one other socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub local: Peer,
    pub remote: Peer,
    /// UDP has none.
    pub state: Option<String>,
    pub owner: Owner,
}

impl Connection {
    /// Either end may have the port that was asked for.
    pub fn matches(&self, query: &Query) -> bool {
        let has_port = |ports: &Ports| ports.contains(self.local.port) || ports.contains(self.remote.port);
        query.ports.as_ref().is_none_or(has_port) && query.accepts_process(&self.owner)
    }

    fn row(&self) -> Vec<String> {
        vec![
            or_unknown(&self.state),
            self.owner.pid.to_string(),
            self.owner.command.clone(),
            self.local.to_string(),
            self.remote.to_string(),
        ]
    }

    fn object(&self, protocol: Protocol) -> Object {
        vec![
            ("protocol", Value::protocol(protocol)),
            ("state", Value::text_or_null(self.state.as_deref())),
            ("pid", Value::pid(self.owner.pid)),
            ("process", Value::text(&self.owner.command)),
            ("local_address", Value::text(&self.local.address)),
            ("local_port", Value::Number(self.local.port.into())),
            ("remote_address", Value::text(&self.remote.address)),
            ("remote_port", Value::Number(self.remote.port.into())),
        ]
    }
}

pub fn print_table(out: &mut impl Write, connections: &[Connection], protocol: Protocol) -> io::Result<()> {
    if connections.is_empty() {
        return writeln!(out, "No visible {protocol} connection matches.");
    }
    let rows = connections.iter().map(Connection::row).collect();
    table::print_rows(out, HEADERS.map(str::to_owned).to_vec(), rows)
}

pub fn print_json(out: &mut impl Write, connections: &[Connection], protocol: Protocol) -> io::Result<()> {
    let objects: Vec<_> = connections.iter().map(|connection| connection.object(protocol)).collect();
    json::print_array(out, &objects)
}
