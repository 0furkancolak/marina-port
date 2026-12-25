//! The checks around every signal, shared by the `kill` command and the watch screen.

use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::sys::signal::{self, Signal};
use nix::unistd::{Pid, getpid};

use crate::error::{Error, Protection};
use crate::listener::{Endpoint, Owner, distinct_owners};
use crate::{lsof, process_tree};

#[cfg(test)]
mod tests;

/// `launchd` on macOS, `init` on Linux.
const FIRST_PROCESS: Pid = Pid::from_raw(1);

const RELEASE_TIMEOUT: Duration = Duration::from_secs(3);
const RELEASE_POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Signalled,
    NoLongerOwner,
}

/// Refuses the processes that would take the system or this program's own terminal down.
pub fn check_allowed(owners: &[Owner]) -> Result<(), Error> {
    let ancestors = process_tree::own_ancestors()?;
    for owner in owners {
        if let Some(reason) = protection(owner.pid, getpid(), &ancestors) {
            return Err(Error::ProtectedOwner { owner: owner.clone(), reason });
        }
    }
    Ok(())
}

fn protection(pid: Pid, own_pid: Pid, ancestors: &[Pid]) -> Option<Protection> {
    if pid == FIRST_PROCESS {
        Some(Protection::FirstProcess)
    } else if pid == own_pid {
        Some(Protection::ThisProgram)
    } else if ancestors.contains(&pid) {
        Some(Protection::Ancestor)
    } else {
        None
    }
}

/// The user may have taken minutes to answer, and the PID may belong to another process by now.
pub fn signal_if_still_owner(endpoint: Endpoint, owner: &Owner, signal: Signal) -> Result<Outcome, Error> {
    let current_owners = distinct_owners(&lsof::scan(&endpoint.query())?);
    if !current_owners.contains(owner) {
        return Ok(Outcome::NoLongerOwner);
    }
    match signal::kill(owner.pid, signal) {
        Ok(()) => Ok(Outcome::Signalled),
        Err(Errno::ESRCH) => Ok(Outcome::NoLongerOwner),
        Err(Errno::EPERM) => Err(Error::PermissionDenied(owner.clone())),
        Err(errno) => Err(Error::SignalFailed { owner: owner.clone(), errno }),
    }
}

/// Waits a few seconds for `is_released` to accept the owners, and returns the last ones seen.
pub fn wait_for_release(
    endpoint: Endpoint,
    stop: &AtomicBool,
    is_released: impl Fn(&[Owner]) -> bool,
) -> Result<Vec<Owner>, Error> {
    let started = Instant::now();
    loop {
        let owners = distinct_owners(&lsof::scan_unless_stopped(&endpoint.query(), stop)?);
        if is_released(&owners) || started.elapsed() >= RELEASE_TIMEOUT {
            return Ok(owners);
        }
        thread::sleep(RELEASE_POLL_INTERVAL);
    }
}
