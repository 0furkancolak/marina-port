//! The checks around every signal, shared by the `kill` command and the watch screen.

use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{Error, Protection};
use crate::listener::{Endpoint, Owner, distinct_owners};
use crate::os::{FIRST_PROCESS, Pid, Refusal, Signal, Target, getpid};
use crate::{process_tree, sockets};

#[cfg(test)]
mod tests;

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
        let reason = if owner.has_ended() {
            Some(Protection::Ended)
        } else {
            protection(owner.pid, getpid(), &ancestors)
        };
        if let Some(reason) = reason {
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
    // Opened before the check, so that the PID cannot change hands after it where that is possible.
    let target = match Target::open(owner.pid) {
        Ok(target) => target,
        Err(refusal) => return explain(refusal, owner),
    };
    let current_owners = distinct_owners(&sockets::scan(&endpoint.query())?);
    if !current_owners.contains(owner) {
        return Ok(Outcome::NoLongerOwner);
    }
    match target.send(signal) {
        Ok(()) => Ok(Outcome::Signalled),
        Err(refusal) => explain(refusal, owner),
    }
}

fn explain(refusal: Refusal, owner: &Owner) -> Result<Outcome, Error> {
    let owner = owner.clone();
    match refusal {
        Refusal::Gone => Ok(Outcome::NoLongerOwner),
        Refusal::NotPermitted => Err(Error::PermissionDenied(owner)),
        #[cfg(windows)]
        Refusal::Critical => Err(Error::ProtectedOwner { owner, reason: Protection::Critical }),
        Refusal::Failed(reason) => Err(Error::SignalFailed { owner, reason }),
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
        let owners = distinct_owners(&sockets::scan_unless_stopped(&endpoint.query(), stop)?);
        if is_released(&owners) || started.elapsed() >= RELEASE_TIMEOUT {
            return Ok(owners);
        }
        thread::sleep(RELEASE_POLL_INTERVAL);
    }
}
