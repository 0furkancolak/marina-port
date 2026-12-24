use std::fmt;

use nix::unistd::Pid;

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

/// Which sockets to look for. Without a port, all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Query {
    pub protocol: Protocol,
    pub port: Option<u16>,
}

/// One port, the target of `kill`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    pub protocol: Protocol,
    pub port: u16,
}

impl Endpoint {
    pub fn query(self) -> Query {
        Query { protocol: self.protocol, port: Some(self.port) }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} port {}", self.protocol, self.port)
    }
}

/// The process behind a listening socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub pid: Pid,
    pub command: String,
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
    /// Looked up separately, see `lsof::add_directories`.
    pub directory: Option<String>,
}

impl Listener {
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
