use std::slice;
use std::sync::atomic::AtomicBool;

use crate::error::Error;
use crate::kill::signals::{self, Outcome};
use crate::listener::{Endpoint, Listener};
use crate::os::{STRONGEST_SIGNAL, Signal};

/// How a close ended, as a message for the user.
pub type CloseResult = Result<String, Error>;

/// One confirmed request to close a process.
pub struct Close {
    pub endpoint: Endpoint,
    pub listener: Listener,
    pub signal: Signal,
}

pub struct FinishedClose {
    pub request: Close,
    pub result: CloseResult,
}

impl FinishedClose {
    /// Only then may the user be offered something stronger.
    pub fn survived_first_signal(&self) -> bool {
        self.request.signal != STRONGEST_SIGNAL && matches!(self.result, Err(Error::PortStillHeld { .. }))
    }
}

/// `stop` cuts the wait short, but a confirmed signal is still sent.
pub fn close(request: Close, stop: &AtomicBool) -> FinishedClose {
    let result = signal_and_wait(&request, stop);
    FinishedClose { request, result }
}

fn signal_and_wait(request: &Close, stop: &AtomicBool) -> CloseResult {
    let Close { endpoint, listener, signal } = request;
    let owner = &listener.owner;
    signals::check_allowed(slice::from_ref(owner))?;
    if signals::signal_if_still_owner(*endpoint, owner, *signal)? == Outcome::NoLongerOwner {
        return Err(Error::OwnerChanged(endpoint.port));
    }
    let remaining = signals::wait_for_release(*endpoint, stop, |owners| !owners.contains(owner))?;
    if remaining.contains(owner) {
        return Err(Error::PortStillHeld { port: endpoint.port, owners: vec![owner.clone()] });
    }
    Ok(format!("{owner} released port {} after {signal}.", endpoint.port))
}
