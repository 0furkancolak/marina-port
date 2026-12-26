use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::AtomicBool;

use crate::error::{Error, join_owners};
use crate::listener::{Endpoint, Owner, Protocol, Query, distinct_owners};
use crate::os::{self, FIRST_SIGNAL, STRONGEST_SIGNAL, Signal};
use crate::ports::Ports;
use crate::table::Columns;
use crate::{sockets, table};
use signals::Outcome;

pub mod signals;
#[cfg(test)]
mod tests;

const MAX_ANSWER_BYTES: u64 = 64;

/// A range typed too wide must not close half of the machine, least of all together with `--yes`.
const MAX_PORTS_AT_ONCE: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Ask,
    AlreadyGiven,
}

/// What to do with a process that survives SIGTERM. Windows has nothing stronger than its first
/// signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escalation {
    Never,
    Sigkill,
}

/// Goes through the ports one by one, each with its own question and checks. A port that could not
/// be closed does not stop the others.
pub fn run(
    protocol: Protocol,
    ports: &Ports,
    confirmation: Confirmation,
    escalation: Escalation,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), Error> {
    if let Some(port) = ports.as_single() {
        return close_port(Endpoint { protocol, port }, confirmation, escalation, input, out);
    }
    let mut failed = Vec::new();
    for port in held_ports(protocol, ports)? {
        match close_port(Endpoint { protocol, port }, confirmation, escalation, input, out) {
            Ok(()) => {}
            // The process that was closed for an earlier port held this one, too.
            Err(Error::NoListener { .. }) => report(out, format_args!("Port {port} is already free.")),
            Err(error) => {
                report(out, format_args!("Port {port}: {error}."));
                failed.push(port);
            }
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(Error::PortsNotClosed(failed)) }
}

fn held_ports(protocol: Protocol, ports: &Ports) -> Result<BTreeSet<u16>, Error> {
    let query = Query { ports: Some(ports.clone()), ..Query::all(protocol) };
    let held: BTreeSet<_> = sockets::scan(&query)?.iter().map(|listener| listener.port).collect();
    match held.len() {
        0 => Err(Error::NoListener { protocol, ports: ports.clone() }),
        1..=MAX_PORTS_AT_ONCE => Ok(held),
        count => Err(Error::TooManyPorts { held: count, accepted: MAX_PORTS_AT_ONCE }),
    }
}

fn close_port(
    endpoint: Endpoint,
    confirmation: Confirmation,
    escalation: Escalation,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), Error> {
    let listeners = sockets::scan(&endpoint.query())?;
    let owners = distinct_owners(&listeners);
    if owners.is_empty() {
        return Err(Error::NoListener { protocol: endpoint.protocol, ports: Ports::single(endpoint.port) });
    }
    signals::check_allowed(&owners)?;
    table::print(out, &listeners, &endpoint.query(), &Columns::basic()).map_err(Error::CannotAsk)?;
    if !is_confirmed(confirmation, FIRST_SIGNAL, &owners, input, out).map_err(Error::CannotAsk)? {
        return Err(Error::NotConfirmed);
    }

    let signalled = signal_all(endpoint, &owners, FIRST_SIGNAL, out)?;
    if signalled.is_empty() {
        return Err(Error::OwnerChanged(endpoint.port));
    }
    let mut remaining = wait_until_free(endpoint)?;

    if escalation == Escalation::Sigkill && STRONGEST_SIGNAL != FIRST_SIGNAL {
        // A process that took the port over in the meantime was never part of the question.
        let survivors: Vec<_> = remaining.iter().filter(|owner| signalled.contains(owner)).cloned().collect();
        if !survivors.is_empty() && confirm_sigkill(confirmation, &survivors, input, out) {
            signal_all(endpoint, &survivors, STRONGEST_SIGNAL, out)?;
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
    is_confirmed(confirmation, STRONGEST_SIGNAL, survivors, input, out).unwrap_or(false)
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
    write!(out, "{} {}? [y/N] ", os::request(signal), join_owners(owners))?;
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
                report(out, format_args!("{} {owner}.", os::report(signal)));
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
