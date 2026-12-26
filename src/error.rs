use std::fmt;
use std::io;
use std::time::Duration;

use crate::availability::PortState;
use crate::listener::{Endpoint, Owner, Protocol};
use crate::os::{FIRST_PROCESS_NAME, HIDDEN_LISTENERS, HINT_FOR_MORE_RIGHTS};
use crate::ports::Ports;

const EXIT_FAILURE: u8 = 1;
const EXIT_USAGE: u8 = 2;

#[derive(Debug)]
pub enum Error {
    Usage(String),
    Io(io::Error),
    #[cfg(unix)]
    CannotStart {
        program: String,
        source: io::Error,
    },
    #[cfg(unix)]
    TimedOut {
        program: String,
        after: Duration,
    },
    #[cfg(unix)]
    OutputTooLarge {
        program: String,
    },
    Interrupted,
    #[cfg(unix)]
    LsofFailed(String),
    #[cfg(unix)]
    UnexpectedLsofOutput(String),
    #[cfg(windows)]
    NoUdpConnections,
    NoListener {
        protocol: Protocol,
        ports: Ports,
    },
    #[cfg(unix)]
    PsFailed(String),
    UnknownAncestors,
    ProtectedOwner {
        owner: Owner,
        reason: Protection,
    },
    NotConfirmed,
    CannotAsk(io::Error),
    OwnerChanged(u16),
    PermissionDenied(Owner),
    SignalFailed {
        owner: Owner,
        reason: String,
    },
    PortStillHeld {
        port: u16,
        owners: Vec<Owner>,
    },
    TooManyPorts {
        held: usize,
        accepted: usize,
    },
    PortsNotClosed(Vec<u16>),
    WaitTimedOut {
        endpoint: Endpoint,
        wanted: PortState,
        after: Duration,
    },
    NoFreePort(u16),
    BrowserFailed(String),
    NotATerminal,
}

/// Why a process is never signalled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    FirstProcess,
    ThisProgram,
    Ancestor,
    /// Another process keeps its socket open.
    Ended,
    #[cfg(windows)]
    Critical,
}

impl fmt::Display for Protection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Protection::FirstProcess => FIRST_PROCESS_NAME,
            Protection::ThisProgram => "which is this program",
            Protection::Ancestor => "because this program runs under it",
            Protection::Ended => "it has ended and an unknown process keeps the port open",
            #[cfg(windows)]
            Protection::Critical => "because Windows would stop together with it",
        })
    }
}

impl Error {
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Usage(_) => EXIT_USAGE,
            _ => EXIT_FAILURE,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Usage(message) => write!(f, "{message}\nTry 'marina-port --help'."),
            Error::Io(error) => write!(f, "{error}"),
            #[cfg(unix)]
            Error::CannotStart { program, source } => write!(f, "cannot run {program}: {source}"),
            #[cfg(unix)]
            Error::TimedOut { program, after } => {
                write!(f, "{program} did not finish within {} seconds", after.as_secs_f32())
            }
            #[cfg(unix)]
            Error::OutputTooLarge { program } => write!(f, "{program} produced too much output"),
            Error::Interrupted => write!(f, "interrupted"),
            #[cfg(unix)]
            Error::LsofFailed(message) => write!(f, "lsof failed: {message}"),
            #[cfg(unix)]
            Error::UnexpectedLsofOutput(detail) => write!(f, "unexpected lsof output: {detail}"),
            #[cfg(windows)]
            Error::NoUdpConnections => {
                write!(f, "Windows does not tell which UDP sockets are connected, use 'list --udp'")
            }
            Error::NoListener { protocol, ports } => {
                write!(f, "no visible process listens on {}{HIDDEN_LISTENERS}", ports.describe(*protocol))
            }
            #[cfg(unix)]
            Error::PsFailed(status) => write!(f, "ps failed: {status}"),
            Error::UnknownAncestors => {
                write!(f, "cannot tell which processes this program runs under, no signal was sent")
            }
            Error::ProtectedOwner { owner, reason } => write!(f, "refusing to signal {owner}, {reason}"),
            Error::NotConfirmed => write!(f, "not confirmed, no signal was sent"),
            Error::CannotAsk(error) => {
                write!(f, "cannot show the target or read the answer: {error}, no signal was sent")
            }
            Error::OwnerChanged(port) => {
                write!(f, "the owner of port {port} changed in the meantime, no signal was sent")
            }
            Error::PermissionDenied(owner) => {
                write!(f, "no permission to signal {owner}, try {HINT_FOR_MORE_RIGHTS}")
            }
            Error::SignalFailed { owner, reason } => write!(f, "cannot signal {owner}: {reason}"),
            Error::PortStillHeld { port, owners } => {
                write!(f, "port {port} is still held by {}", join_owners(owners))
            }
            Error::TooManyPorts { held, accepted } => {
                write!(
                    f,
                    "{held} of these ports are held, kill accepts {accepted} at once, no signal was sent"
                )
            }
            Error::PortsNotClosed(ports) => {
                let ports: Vec<_> = ports.iter().map(u16::to_string).collect();
                write!(f, "not closed: {}", ports.join(", "))
            }
            Error::WaitTimedOut { endpoint, wanted, after } => {
                let seconds = after.as_secs();
                let unit = if seconds == 1 { "second" } else { "seconds" };
                write!(f, "{endpoint} was not {} within {seconds} {unit}", wanted.name())
            }
            Error::NoFreePort(first) => write!(f, "no free port from {first} on"),
            Error::BrowserFailed(url) => write!(f, "could not open {url}, there may be no browser"),
            Error::NotATerminal => write!(f, "watch needs a terminal, use 'marina-port list' in scripts"),
        }
    }
}

pub fn join_owners(owners: &[Owner]) -> String {
    owners.iter().map(Owner::to_string).collect::<Vec<_>>().join(", ")
}
