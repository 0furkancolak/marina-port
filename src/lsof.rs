//! Asks `lsof` for the listening TCP sockets.

mod parser;

use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::error::Error;
use crate::listener::Listener;
use crate::platform::LSOF;
use crate::process::{self, Limits, Output};

const LIMITS: Limits = Limits { timeout: Duration::from_secs(5), max_output_bytes: 4 * 1024 * 1024 };

const ARGUMENTS: [&str; 7] = [
    "-nP", // numeric addresses and ports, so no DNS lookups
    "-w",  // no warnings about unreadable file systems
    "+c",  // full command names instead of the first nine characters
    "0",
    "-iTCP",
    "-sTCP:LISTEN",
    "-FpcfnT", // machine-readable: PID, command, file, name and TCP state
];

/// `lsof` also exits with 1 when nothing matched.
const EXIT_NO_MATCH: i32 = 1;

const MAX_MESSAGE_CHARS: usize = 300;

pub fn scan(port: Option<u16>) -> Result<Vec<Listener>, Error> {
    scan_unless_stopped(port, &AtomicBool::new(false))
}

/// Gives up and ends `lsof` as soon as `stop` becomes true.
pub fn scan_unless_stopped(port: Option<u16>, stop: &AtomicBool) -> Result<Vec<Listener>, Error> {
    let output = process::run(Command::new(LSOF).args(ARGUMENTS), &LIMITS, stop)?;
    check_status(&output)?;
    let mut listeners = parser::parse(&String::from_utf8_lossy(&output.stdout))?;
    listeners.retain(|listener| port.is_none_or(|port| listener.port == port));
    Ok(listeners)
}

fn check_status(output: &Output) -> Result<(), Error> {
    let nothing_matched = output.status.code() == Some(EXIT_NO_MATCH) && output.stderr.is_empty();
    if output.status.success() || nothing_matched {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    let message = parser::printable(message.trim()).chars().take(MAX_MESSAGE_CHARS).collect::<String>();
    Err(Error::LsofFailed(if message.is_empty() { output.status.to_string() } else { message }))
}
