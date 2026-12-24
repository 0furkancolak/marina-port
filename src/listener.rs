use std::fmt;

use nix::unistd::Pid;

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

/// One listening TCP socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listener {
    pub port: u16,
    pub address: String,
    pub owner: Owner,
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
