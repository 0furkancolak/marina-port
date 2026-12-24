use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;

use crate::error::{Error, join_owners};
use crate::listener::{Owner, Protocol, Query, distinct_owners};
use crate::table::Columns;
use crate::{lsof, table};

#[cfg(test)]
mod tests;

/// `launchd` on macOS, `init` on Linux.
const FIRST_PROCESS: Pid = Pid::from_raw(1);

const RELEASE_TIMEOUT: Duration = Duration::from_secs(3);
const RELEASE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const MAX_ANSWER_BYTES: u64 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Ask,
    AlreadyGiven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Signalled,
    NoLongerOwner,
}

pub fn run(
    protocol: Protocol,
    port: u16,
    confirmation: Confirmation,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), Error> {
    let query = Query::single_port(protocol, port);
    let listeners = lsof::scan(query)?;
    let owners = distinct_owners(&listeners);
    check_targets(protocol, port, &owners)?;
    table::print(out, &listeners, query, Columns::Basic).map_err(Error::CannotAsk)?;
    if confirmation == Confirmation::Ask && !confirm(&owners, input, out).map_err(Error::CannotAsk)? {
        return Err(Error::NotConfirmed);
    }
    if !terminate_all(query, port, &owners, out)? {
        return Err(Error::OwnerChanged(port));
    }
    wait_for_release(query, port)?;
    report(out, format_args!("Port {port} is free."));
    Ok(())
}

fn check_targets(protocol: Protocol, port: u16, owners: &[Owner]) -> Result<(), Error> {
    if owners.is_empty() {
        return Err(Error::NoListener { protocol, port });
    }
    match owners.iter().find(|owner| owner.pid == FIRST_PROCESS) {
        Some(owner) => Err(Error::ProtectedOwner(owner.clone())),
        None => Ok(()),
    }
}

/// Anything but a clear yes, including the end of the input, counts as no.
fn confirm(owners: &[Owner], input: &mut impl BufRead, out: &mut impl Write) -> io::Result<bool> {
    write!(out, "Send SIGTERM to {}? [y/N] ", join_owners(owners))?;
    out.flush()?;
    let mut answer = Vec::new();
    input.take(MAX_ANSWER_BYTES).read_until(b'\n', &mut answer)?;
    let answer = answer.trim_ascii();
    Ok(answer.eq_ignore_ascii_case(b"y") || answer.eq_ignore_ascii_case(b"yes"))
}

/// Returns whether at least one process was signalled.
fn terminate_all(query: Query, port: u16, owners: &[Owner], out: &mut impl Write) -> Result<bool, Error> {
    let mut any_signalled = false;
    for owner in owners {
        match terminate_if_still_owner(query, owner)? {
            Outcome::Signalled => {
                any_signalled = true;
                report(out, format_args!("Sent SIGTERM to {owner}."));
            }
            Outcome::NoLongerOwner => {
                report(out, format_args!("Skipped {owner}, it no longer holds port {port}."));
            }
        }
    }
    Ok(any_signalled)
}

/// Once signals are being sent, a reader that went away must not stop the rest of the work. The exit
/// code still tells how it ended.
fn report(out: &mut impl Write, message: fmt::Arguments<'_>) {
    let _ = writeln!(out, "{message}");
}

/// The user may have taken minutes to answer, and the PID may belong to another process by now.
fn terminate_if_still_owner(query: Query, owner: &Owner) -> Result<Outcome, Error> {
    let current_owners = distinct_owners(&lsof::scan(query)?);
    if !current_owners.contains(owner) {
        return Ok(Outcome::NoLongerOwner);
    }
    match signal::kill(owner.pid, Signal::SIGTERM) {
        Ok(()) => Ok(Outcome::Signalled),
        Err(Errno::ESRCH) => Ok(Outcome::NoLongerOwner),
        Err(Errno::EPERM) => Err(Error::PermissionDenied(owner.clone())),
        Err(errno) => Err(Error::SignalFailed { owner: owner.clone(), errno }),
    }
}

fn wait_for_release(query: Query, port: u16) -> Result<(), Error> {
    let started = Instant::now();
    loop {
        let owners = distinct_owners(&lsof::scan(query)?);
        if owners.is_empty() {
            return Ok(());
        }
        if started.elapsed() >= RELEASE_TIMEOUT {
            return Err(Error::PortStillHeld { port, owners });
        }
        thread::sleep(RELEASE_POLL_INTERVAL);
    }
}
