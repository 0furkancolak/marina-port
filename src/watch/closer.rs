use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use nix::sys::signal::Signal;

use crate::error::Error;
use crate::kill::signals::{self, Outcome};
use crate::listener::{Endpoint, Owner};

/// How a close ended, as a message for the user.
pub type CloseResult = Result<String, Error>;

/// Closes one process at a time on its own thread, because waiting for it takes seconds.
/// Dropping it cuts that wait short, but a confirmed signal is still sent.
pub struct Closer {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<CloseResult>>,
}

impl Closer {
    pub fn new(stop: Arc<AtomicBool>) -> Self {
        Closer { stop, thread: None }
    }

    pub fn is_busy(&self) -> bool {
        self.thread.is_some()
    }

    pub fn start(&mut self, endpoint: Endpoint, owner: Owner) {
        let stop = Arc::clone(&self.stop);
        self.thread = Some(thread::spawn(move || close(endpoint, &owner, &stop)));
    }

    /// The result of the close that was started last, once.
    pub fn take_result(&mut self) -> Option<CloseResult> {
        let thread = self.thread.take_if(|thread| thread.is_finished())?;
        Some(thread.join().unwrap_or(Err(Error::Interrupted)))
    }
}

impl Drop for Closer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // The screen that would have shown the result is gone.
            let _ = thread.join();
        }
    }
}

fn close(endpoint: Endpoint, owner: &Owner, stop: &AtomicBool) -> CloseResult {
    signals::check_allowed(slice::from_ref(owner))?;
    if signals::signal_if_still_owner(endpoint, owner, Signal::SIGTERM)? == Outcome::NoLongerOwner {
        return Err(Error::OwnerChanged(endpoint.port));
    }
    let remaining = signals::wait_for_release(endpoint, stop, |owners| !owners.contains(owner))?;
    if remaining.contains(owner) {
        return Err(Error::PortStillHeld { port: endpoint.port, owners: vec![owner.clone()] });
    }
    Ok(format!("{owner} released port {} after SIGTERM.", endpoint.port))
}
