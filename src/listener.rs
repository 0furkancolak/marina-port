use std::fmt;
use std::net::IpAddr;

use crate::os::Pid;

use crate::ports::Ports;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Udp,
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Protocol::Tcp => "TCP",
            Protocol::Udp => "UDP",
        })
    }
}

/// Which listeners a command is about. Every part that is not set accepts everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub protocol: Protocol,
    pub ports: Option<Ports>,
    /// Part of the process name, in lower case.
    pub process: Option<String>,
    pub exposure: Exposure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
    Any,
    ExposedOnly,
}

impl Query {
    pub fn all(protocol: Protocol) -> Self {
        Query { protocol, ports: None, process: None, exposure: Exposure::Any }
    }

    pub fn accepts(&self, listener: &Listener) -> bool {
        self.ports.as_ref().is_none_or(|ports| ports.contains(listener.port))
            && self.accepts_process(&listener.owner)
            && (self.exposure == Exposure::Any || listener.is_exposed())
    }

    pub fn accepts_process(&self, owner: &Owner) -> bool {
        self.process.as_ref().is_none_or(|name| owner.command.to_lowercase().contains(name))
    }

    /// True when something specific was asked for, so that finding nothing is an answer.
    pub fn is_specific(&self) -> bool {
        self.ports.is_some() || self.process.is_some() || self.exposure == Exposure::ExposedOnly
    }
}

/// One port, the target of `kill`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    pub protocol: Protocol,
    pub port: u16,
}

impl Endpoint {
    pub fn query(self) -> Query {
        Query { ports: Some(Ports::single(self.port)), ..Query::all(self.protocol) }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} port {}", self.protocol, self.port)
    }
}

/// Stands for the name of a process that has ended while another one keeps its socket open. Only
/// Windows still tells the PID of such a process.
pub const ENDED_PROCESS: &str = "(ended)";

/// The process behind a listening socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub pid: Pid,
    pub command: String,
}

impl Owner {
    /// Then the PID may belong to a process that has nothing to do with the socket.
    pub fn has_ended(&self) -> bool {
        cfg!(windows) && self.command == ENDED_PROCESS
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (PID {})", self.command, self.pid)
    }
}

/// One listening TCP socket, or one UDP socket that accepts datagrams from anyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub port: u16,
    pub address: String,
    pub owner: Owner,
    pub user: Option<String>,
    /// Looked up separately, see `sockets::add_directories`.
    pub directory: Option<String>,
}

impl Listener {
    /// Whether other machines may reach it, as far as the address tells. A firewall is not considered.
    pub fn is_exposed(&self) -> bool {
        let address = self.address.trim_matches(['[', ']']);
        !address.parse::<IpAddr>().is_ok_and(|ip| ip.to_canonical().is_loopback())
    }

    /// The same process on the same port and address. What else is known about it may differ.
    pub fn is_same_socket(&self, other: &Listener) -> bool {
        (self.port, &self.address, &self.owner) == (other.port, &other.address, &other.owner)
    }
}

/// Each process once, even when it listens on several addresses.
pub fn distinct_owners(listeners: &[Listener]) -> Vec<Owner> {
    let mut owners: Vec<Owner> = Vec::new();
    for listener in listeners {
        if !owners.contains(&listener.owner) {
            owners.push(listener.owner.clone());
        }
    }
    owners
}
