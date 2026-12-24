use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::AtomicBool;

use nix::sys::signal::Signal;

use crate::error::{Error, join_owners};
use crate::listener::{Endpoint, Owner, distinct_owners};
use crate::table::Columns;
use crate::{lsof, table};
use signals::Outcome;

pub mod signals;
#[cfg(test)]
mod tests;

const MAX_ANSWER_BYTES: u64 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Ask,
    AlreadyGiven,
}

/// What to do with a process that survives SIGTERM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escalation {
    Never,
    Sigkill,
}

pub fn run(
    endpoint: Endpoint,
    confirmation: Confirmation,
    escalation: Escalation,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), Error> {
    let listeners = lsof::scan(endpoint.query())?;
    let owners = distinct_owners(&listeners);
    if owners.is_empty() {
        return Err(Error::NoListener(endpoint));
    }
    signals::check_allowed(&owners)?;
    table::print(out, &listeners, endpoint.query(), Columns::Basic).map_err(Error::CannotAsk)?;
    if !is_confirmed(confirmation, Signal::SIGTERM, &owners, input, out).map_err(Error::CannotAsk)? {
        return Err(Error::NotConfirmed);
    }

    let signalled = signal_all(endpoint, &owners, Signal::SIGTERM, out)?;
    if signalled.is_empty() {
        return Err(Error::OwnerChanged(endpoint.port));
    }
    let mut remaining = wait_until_free(endpoint)?;

    if escalation == Escalation::Sigkill {
        // A process that took the port over in the meantime was never part of the question.
        let survivors: Vec<_> = remaining.iter().filter(|owner| signalled.contains(owner)).cloned().collect();
        if !survivors.is_empty() && confirm_sigkill(confirmation, &survivors, input, out) {
            signal_all(endpoint, &survivors, Signal::SIGKILL, out)?;
            remaining = wait_until_free(endpoint)?;
        }
    }
    if !remaining.is_empty() {
        return Err(Error::PortStillHeld { port: endpoint.port, owners: remaining });
    }
    report(out, format_args!("Port {} is free.", endpoint.port));
    Ok(())
}

fn wait_until_free(endpoint: Endpoint) -> Result<Vec<Owner>, Error> {
    signals::wait_for_release(endpoint, &AtomicBool::new(false), <[Owner]>::is_empty)
}

/// A question that cannot be shown or answered counts as no. The caller then reports that the port
/// is still held.
fn confirm_sigkill(
    confirmation: Confirmation,
    survivors: &[Owner],
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> bool {
    report(out, format_args!("SIGTERM was not enough. SIGKILL gives no chance to save anything."));
    is_confirmed(confirmation, Signal::SIGKILL, survivors, input, out).unwrap_or(false)
}

fn is_confirmed(
    confirmation: Confirmation,
    signal: Signal,
    owners: &[Owner],
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> io::Result<bool> {
    match confirmation {
        Confirmation::Ask => ask(signal, owners, input, out),
        Confirmation::AlreadyGiven => Ok(true),
    }
}

/// Anything but a clear yes, including the end of the input, counts as no.
fn ask(signal: Signal, owners: &[Owner], input: &mut impl BufRead, out: &mut impl Write) -> io::Result<bool> {
    write!(out, "Send {signal} to {}? [y/N] ", join_owners(owners))?;
    out.flush()?;
    let mut answer = Vec::new();
    input.take(MAX_ANSWER_BYTES).read_until(b'\n', &mut answer)?;
    let answer = answer.trim_ascii();
    Ok(answer.eq_ignore_ascii_case(b"y") || answer.eq_ignore_ascii_case(b"yes"))
}

/// Returns the processes that were signalled.
fn signal_all(
    endpoint: Endpoint,
    owners: &[Owner],
    signal: Signal,
    out: &mut impl Write,
) -> Result<Vec<Owner>, Error> {
    let mut signalled = Vec::new();
    for owner in owners {
        match signals::signal_if_still_owner(endpoint, owner, signal)? {
            Outcome::Signalled => {
                signalled.push(owner.clone());
                report(out, format_args!("Sent {signal} to {owner}."));
            }
            Outcome::NoLongerOwner => {
                report(out, format_args!("Skipped {owner}, it no longer holds port {}.", endpoint.port));
            }
        }
    }
    Ok(signalled)
}

/// Once signals are being sent, a reader that went away must not stop the rest of the work. The exit
/// code still tells how it ended.
fn report(out: &mut impl Write, message: fmt::Arguments<'_>) {
    let _ = writeln!(out, "{message}");
}
