//! Parses the output of `lsof -F pcfnT`.
//!
//! Every line is a one-letter field name followed by its value. `p` starts a process and `f` starts
//! one of its open files; the lines that follow describe whichever was started last.

use nix::unistd::Pid;

use crate::error::Error;
use crate::listener::{Listener, Owner};

#[cfg(test)]
mod tests;

const LISTEN_STATE: &str = "ST=LISTEN";

/// What `lsof` prints for a socket that has no port.
const NO_PORT: &str = "*";

#[derive(Default)]
struct Socket {
    name: Option<String>,
    is_listening: bool,
}

#[derive(Default)]
struct Parser {
    pid: Option<Pid>,
    command: Option<String>,
    socket: Option<Socket>,
    listeners: Vec<Listener>,
}

/// Returns the listeners ordered by port, PID and address, without duplicates.
pub fn parse(output: &str) -> Result<Vec<Listener>, Error> {
    let mut parser = Parser::default();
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
    fn read_line(&mut self, line: &str) -> Result<(), Error> {
        let mut chars = line.chars();
        let Some(field) = chars.next() else { return Ok(()) };
        let value = chars.as_str();
        match field {
            'p' => self.start_process(value)?,
            'c' => self.command = Some(printable(&unescape(value))),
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

    fn finish_socket(&mut self) -> Result<(), Error> {
        let Some(socket) = self.socket.take().filter(|socket| socket.is_listening) else {
            return Ok(());
        };
        let name = socket.name.ok_or_else(|| unexpected("socket without an address", ""))?;
        let Some((address, port)) = split_name(&name)? else { return Ok(()) };
        let pid = self.pid.ok_or_else(|| unexpected("socket without a PID", &name))?;
        let command = self.command.clone().ok_or_else(|| unexpected("process without a name", &name))?;
        self.listeners.push(Listener { port, address, owner: Owner { pid, command } });
        Ok(())
    }
}

/// Zero and negative numbers address process groups in `kill(2)`, so they must never get through.
fn parse_pid(text: &str) -> Result<Pid, Error> {
    match text.parse() {
        Ok(pid) if pid > 0 => Ok(Pid::from_raw(pid)),
        _ => Err(unexpected("invalid PID", text)),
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

/// Undoes the `\xNN` and `\\` escapes that `lsof` uses in command names.
fn unescape(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('\\') {
        let (before, escape) = rest.split_at(start);
        bytes.extend_from_slice(before.as_bytes());
        let (byte, escape_length) = decode_escape(escape);
        bytes.push(byte);
        rest = &escape[escape_length..];
    }
    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Returns the byte behind the escape at the start of `text` and the length of that escape.
/// A backslash that starts no known escape stands for itself.
fn decode_escape(text: &str) -> (u8, usize) {
    const HEX_ESCAPE_LENGTH: usize = r"\xNN".len();
    if text.starts_with(r"\\") {
        return (b'\\', r"\\".len());
    }
    let digits = text.strip_prefix(r"\x").and_then(|digits| digits.get(..2));
    match digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
        Some(byte) => (byte, HEX_ESCAPE_LENGTH),
        None => (b'\\', 1),
    }
}

/// Process names are chosen by others, so they must not be able to send terminal control codes.
pub fn printable(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { char::REPLACEMENT_CHARACTER } else { c }).collect()
}

fn unexpected(problem: &str, text: &str) -> Error {
    const MAX_QUOTED_CHARS: usize = 80;
    let quoted: String = text.chars().take(MAX_QUOTED_CHARS).collect();
    Error::UnexpectedLsofOutput(format!("{problem} {quoted:?}"))
}
