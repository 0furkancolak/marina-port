use std::io;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use nix::errno::Errno;
use nix::sys::signal;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

pub use nix::sys::signal::Signal;
pub use nix::unistd::{Pid, getpid};

use super::Refusal;

mod browser;

pub use browser::open_in_browser;

/// `launchd` on macOS, `init` on Linux.
pub const FIRST_PROCESS: Pid = Pid::from_raw(1);
pub const FIRST_PROCESS_NAME: &str = "the system's first process";

pub const FIRST_SIGNAL: Signal = Signal::SIGTERM;
/// For a process that survives the first one.
pub const STRONGEST_SIGNAL: Signal = Signal::SIGKILL;

pub const HINT_FOR_MORE_RIGHTS: &str = "sudo";
pub const HIDDEN_LISTENERS: &str = " (processes of other users may need sudo)";

/// A process that is about to get a signal.
pub struct Target(Pid);

impl Target {
    pub fn open(pid: Pid) -> Result<Self, Refusal> {
        Ok(Target(pid))
    }

    pub fn send(&self, signal: Signal) -> Result<(), Refusal> {
        signal::kill(self.0, signal).map_err(|errno| match errno {
            Errno::ESRCH => Refusal::Gone,
            Errno::EPERM => Refusal::NotPermitted,
            errno => Refusal::Failed(errno.desc().to_owned()),
        })
    }
}

/// The start of the question, followed by the processes.
pub fn request(signal: Signal) -> String {
    format!("Send {signal} to")
}

/// The start of the report, followed by the process.
pub fn report(signal: Signal) -> String {
    format!("Sent {signal} to")
}

/// Raises the flag instead of ending the program.
pub fn stop_on_signals() -> io::Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    Ok(stop)
}
