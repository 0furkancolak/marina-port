use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::error::Error;
use crate::listener::Listener;
use crate::lsof;

pub type ScanResult = Result<Vec<Listener>, Error>;

/// Scans on its own thread, so a slow `lsof` never blocks the keyboard.
/// Dropping it ends the thread together with any `lsof` that is still running.
pub struct Scanner {
    results: Receiver<ScanResult>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Scanner {
    pub fn start(port: Option<u16>, interval: Duration, stop: Arc<AtomicBool>) -> Self {
        let (sender, results) = mpsc::channel();
        let thread_stop = Arc::clone(&stop);
        let thread = thread::spawn(move || scan_repeatedly(port, interval, &thread_stop, &sender));
        Scanner { results, stop, thread: Some(thread) }
    }

    pub fn latest(&self) -> Option<ScanResult> {
        self.results.try_iter().last()
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            // A panic in the thread has already been printed, and there is nothing left to clean up.
            let _ = thread.join();
        }
    }
}

fn scan_repeatedly(port: Option<u16>, interval: Duration, stop: &AtomicBool, results: &Sender<ScanResult>) {
    while !stop.load(Ordering::Relaxed) {
        if results.send(lsof::scan_unless_stopped(port, stop)).is_err() {
            return;
        }
        thread::park_timeout(interval);
    }
}
