//! Parses the sockets in the output of `lsof -FpcLfnT`.

use nix::unistd::Pid;

use super::fields::{parse_pid, split_line, unescape, unexpected};
use crate::connections::{Connection, Peer};
use crate::error::Error;
use crate::listener::{Listener, Owner, Protocol};
use crate::text::printable;

#[cfg(test)]
mod tests;

const STATE_PREFIX: &str = "ST=";
const LISTEN_STATE: &str = "LISTEN";

/// What `lsof` prints for a socket that has no port.
const NO_PORT: &str = "*";

/// Separates the local from the remote address of a connected socket.
const REMOTE_ARROW: &str = "->";

/// A socket as `lsof` describes it. Which parts must be there depends on what it is used for.
#[derive(Clone, Default)]
struct RawSocket {
    pid: Option<Pid>,
    command: Option<String>,
    user: Option<String>,
    name: Option<String>,
    state: Option<String>,
}

/// Returns the listeners ordered by port, PID and address, without duplicates.
pub fn parse_listeners(output: &str, protocol: Protocol) -> Result<Vec<Listener>, Error> {
    let mut listeners = Vec::new();
    for socket in read_sockets(output)?.iter().filter(|socket| socket.accepts_anyone(protocol)) {
        listeners.extend(socket.to_listener()?);
    }
    listeners.sort_by(|a, b| (a.port, a.owner.pid, &a.address).cmp(&(b.port, b.owner.pid, &b.address)));
    listeners.dedup();
    Ok(listeners)
}

/// Returns the connections ordered by local end, remote end and PID, without duplicates.
pub fn parse_connections(output: &str) -> Result<Vec<Connection>, Error> {
    let mut connections = Vec::new();
    for socket in read_sockets(output)? {
        connections.extend(socket.to_connection()?);
    }
    connections.sort_by(|a, b| (&a.local, &a.remote, a.owner.pid).cmp(&(&b.local, &b.remote, b.owner.pid)));
    connections.dedup();
    Ok(connections)
}

fn read_sockets(output: &str) -> Result<Vec<RawSocket>, Error> {
    let mut sockets: Vec<RawSocket> = Vec::new();
    let mut process = RawSocket::default();
    let mut is_in_file = false;
    for line in output.lines() {
        let Some((field, value)) = split_line(line) else { continue };
        match field {
            'p' => {
                process = RawSocket { pid: Some(parse_pid(value)?), ..RawSocket::default() };
                is_in_file = false;
            }
            'c' => process.command = Some(printable(&unescape(value))),
            'L' => process.user = Some(printable(&unescape(value))),
            'f' => {
                sockets.push(process.clone());
                is_in_file = true;
            }
            'n' | 'T' => {
                let socket = sockets.last_mut().filter(|_| is_in_file);
                let socket = socket.ok_or_else(|| unexpected("field without an open file", line))?;
                socket.set(field, value);
            }
            // Any field a newer lsof may add on its own.
            _ => {}
        }
    }
    Ok(sockets)
}

impl RawSocket {
    fn set(&mut self, field: char, value: &str) {
        if field == 'n' {
            self.name = Some(value.to_owned());
        } else if let Some(state) = value.strip_prefix(STATE_PREFIX) {
            self.state = Some(printable(state));
        }
    }

    /// UDP has no listening state, but a socket that is connected to one peer ignores all others.
    fn accepts_anyone(&self, protocol: Protocol) -> bool {
        match protocol {
            Protocol::Tcp => self.state.as_deref() == Some(LISTEN_STATE),
            Protocol::Udp => self.name.as_ref().is_some_and(|name| !name.contains(REMOTE_ARROW)),
        }
    }

    /// A socket without a port gives `None`.
    fn to_listener(&self) -> Result<Option<Listener>, Error> {
        let name = self.name.as_ref().ok_or_else(|| unexpected("socket without an address", ""))?;
        let Some(Peer { port, address }) = parse_peer(name)? else { return Ok(None) };
        let (owner, user) = (self.owner(name)?, self.user.clone());
        Ok(Some(Listener { port, address, owner, user, directory: None }))
    }

    /// A socket without a remote end gives `None`.
    fn to_connection(&self) -> Result<Option<Connection>, Error> {
        let Some(name) = &self.name else { return Ok(None) };
        let Some((local, remote)) = name.split_once(REMOTE_ARROW) else { return Ok(None) };
        let (Some(local), Some(remote)) = (parse_peer(local)?, parse_peer(remote)?) else { return Ok(None) };
        Ok(Some(Connection { local, remote, state: self.state.clone(), owner: self.owner(name)? }))
    }

    fn owner(&self, name: &str) -> Result<Owner, Error> {
        let pid = self.pid.ok_or_else(|| unexpected("socket without a PID", name))?;
        let command = self.command.clone().ok_or_else(|| unexpected("process without a name", name))?;
        Ok(Owner { pid, command })
    }
}

/// Splits `127.0.0.1:80`, `[::1]:80` or `*:80`. `*:*` has no port and gives `None`.
fn parse_peer(name: &str) -> Result<Option<Peer>, Error> {
    let (address, port) = name.rsplit_once(':').ok_or_else(|| unexpected("address without a port", name))?;
    if port == NO_PORT {
        return Ok(None);
    }
    match port.parse() {
        Ok(port) if port != 0 => Ok(Some(Peer { port, address: printable(address) })),
        _ => Err(unexpected("invalid port", name)),
    }
}
