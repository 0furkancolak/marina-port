use std::fmt;
use std::io;
use std::time::Duration;

use nix::errno::Errno;

use crate::listener::Owner;

const EXIT_FAILURE: u8 = 1;
const EXIT_USAGE: u8 = 2;

#[derive(Debug)]
pub enum Error {
    Usage(String),
    Io(io::Error),
    CannotStart { program: String, source: io::Error },
    TimedOut { program: String, after: Duration },
    OutputTooLarge { program: String },
    Interrupted,
    LsofFailed(String),
    UnexpectedLsofOutput(String),
    NoListener(u16),
    ProtectedOwner(Owner),
    NotConfirmed,
    OwnerChanged(u16),
    PermissionDenied(Owner),
    SignalFailed { owner: Owner, errno: Errno },
    PortStillHeld { port: u16, owners: Vec<Owner> },
    NotATerminal,
}

impl Error {
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Usage(_) => EXIT_USAGE,
            _ => EXIT_FAILURE,
        }
    }

    /// True when the reader of our output went away, as in `marina-port | head -1`.
    pub fn is_broken_pipe(&self) -> bool {
        matches!(self, Error::Io(error) if error.kind() == io::ErrorKind::BrokenPipe)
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
            Error::CannotStart { program, source } => write!(f, "cannot run {program}: {source}"),
            Error::TimedOut { program, after } => {
                write!(f, "{program} did not finish within {} seconds", after.as_secs_f32())
            }
            Error::OutputTooLarge { program } => write!(f, "{program} produced too much output"),
            Error::Interrupted => write!(f, "interrupted"),
            Error::LsofFailed(message) => write!(f, "lsof failed: {message}"),
            Error::UnexpectedLsofOutput(detail) => write!(f, "unexpected lsof output: {detail}"),
            Error::NoListener(port) => write!(
                f,
                "no visible process listens on TCP port {port} (processes of other users may need sudo)"
            ),
            Error::ProtectedOwner(owner) => {
                write!(f, "refusing to signal {owner}, the system's first process")
            }
            Error::NotConfirmed => write!(f, "not confirmed, no signal was sent"),
            Error::OwnerChanged(port) => {
                write!(f, "the owner of port {port} changed in the meantime, no signal was sent")
            }
            Error::PermissionDenied(owner) => write!(f, "no permission to signal {owner}, try sudo"),
            Error::SignalFailed { owner, errno } => write!(f, "cannot signal {owner}: {}", errno.desc()),
            Error::PortStillHeld { port, owners } => {
                write!(f, "port {port} is still held by {}", join_owners(owners))
            }
            Error::NotATerminal => write!(f, "watch needs a terminal, use 'marina-port list' in scripts"),
        }
    }
}

pub fn join_owners(owners: &[Owner]) -> String {
    owners.iter().map(Owner::to_string).collect::<Vec<_>>().join(", ")
}
