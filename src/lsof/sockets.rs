//! Parses the sockets in the output of `lsof -FpcLfnT`.

use nix::unistd::Pid;

use super::fields::{parse_pid, printable, split_line, unescape, unexpected};
use crate::error::Error;
use crate::listener::{Listener, Owner, Protocol};

#[cfg(test)]
mod tests;

const LISTEN_STATE: &str = "ST=LISTEN";

/// What `lsof` prints for a socket that has no port.
const NO_PORT: &str = "*";

/// Separates the local from the remote address of a connected socket.
const REMOTE_ARROW: &str = "->";

#[derive(Default)]
struct Socket {
    name: Option<String>,
    is_listening: bool,
}

struct Parser {
    protocol: Protocol,
    pid: Option<Pid>,
    command: Option<String>,
    user: Option<String>,
    socket: Option<Socket>,
    listeners: Vec<Listener>,
}

/// Returns the listeners ordered by port, PID and address, without duplicates.
pub fn parse(output: &str, protocol: Protocol) -> Result<Vec<Listener>, Error> {
    let mut parser = Parser::new(protocol);
    for line in output.lines() {
        parser.read_line(line)?;
    }
    parser.finish_socket()?;

    let mut listeners = parser.listeners;
    listeners.sort_by(|a, b| (a.port, a.owner.pid, &a.address).cmp(&(b.port, b.owner.pid, &b.address)));
    listeners.dedup();
    Ok(listeners)
}

impl Parser {
    fn new(protocol: Protocol) -> Self {
        Parser { protocol, pid: None, command: None, user: None, socket: None, listeners: Vec::new() }
    }

    fn read_line(&mut self, line: &str) -> Result<(), Error> {
        let Some((field, value)) = split_line(line) else { return Ok(()) };
        match field {
            'p' => self.start_process(value)?,
            'c' => self.command = Some(printable(&unescape(value))),
            'L' => self.user = Some(printable(&unescape(value))),
            'f' => self.start_socket()?,
            'n' => self.current_socket(line)?.name = Some(value.to_owned()),
            'T' if value == LISTEN_STATE => self.current_socket(line)?.is_listening = true,
            // Queue sizes, and any field a newer lsof may add on its own.
            _ => {}
        }
        Ok(())
    }

    fn start_process(&mut self, pid: &str) -> Result<(), Error> {
        self.finish_socket()?;
        self.pid = Some(parse_pid(pid)?);
        self.command = None;
        self.user = None;
        Ok(())
    }

    fn start_socket(&mut self) -> Result<(), Error> {
        self.finish_socket()?;
        self.socket = Some(Socket::default());
        Ok(())
    }

    fn current_socket(&mut self, line: &str) -> Result<&mut Socket, Error> {
        self.socket.as_mut().ok_or_else(|| unexpected("field without an open file", line))
    }

    /// UDP has no listening state, but a socket that is connected to one peer ignores all others.
    fn accepts_anyone(&self, socket: &Socket) -> bool {
        match self.protocol {
            Protocol::Tcp => socket.is_listening,
            Protocol::Udp => socket.name.as_ref().is_some_and(|name| !name.contains(REMOTE_ARROW)),
        }
    }

    fn finish_socket(&mut self) -> Result<(), Error> {
        let Some(socket) = self.socket.take().filter(|socket| self.accepts_anyone(socket)) else {
            return Ok(());
        };
        let name = socket.name.ok_or_else(|| unexpected("socket without an address", ""))?;
        let Some((address, port)) = split_name(&name)? else { return Ok(()) };
        let pid = self.pid.ok_or_else(|| unexpected("socket without a PID", &name))?;
        let command = self.command.clone().ok_or_else(|| unexpected("process without a name", &name))?;
        let owner = Owner { pid, command };
        self.listeners.push(Listener { port, address, owner, user: self.user.clone(), directory: None });
        Ok(())
    }
}

/// Splits `127.0.0.1:80`, `[::1]:80` or `*:80`. A socket without a port gives `None`.
fn split_name(name: &str) -> Result<Option<(String, u16)>, Error> {
    let (address, port) = name.rsplit_once(':').ok_or_else(|| unexpected("address without a port", name))?;
    if port == NO_PORT {
        return Ok(None);
    }
    match port.parse() {
        Ok(port) if port != 0 => Ok(Some((printable(address), port))),
        _ => Err(unexpected("invalid port", name)),
    }
}
