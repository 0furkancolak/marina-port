use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::error::Error;
use crate::listener::{Listener, Query};
use crate::lsof;
use crate::table::{Column, Columns};

pub type ScanResult = Result<Vec<Listener>, Error>;

/// Scans on its own thread, so a slow `lsof` never blocks the keyboard.
/// Dropping it ends the thread together with any `lsof` that is still running.
pub struct Scanner {
    results: Receiver<ScanResult>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Scanner {
    pub fn start(query: Query, columns: Columns, interval: Duration, stop: Arc<AtomicBool>) -> Self {
        let (sender, results) = mpsc::channel();
        let thread_stop = Arc::clone(&stop);
        let thread = thread::spawn(move || scan_repeatedly(query, columns, interval, &thread_stop, &sender));
        Scanner { results, stop, thread: Some(thread) }
    }

    /// Scans now instead of at the end of the interval.
    pub fn scan_soon(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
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

fn scan_repeatedly(
    query: Query,
    columns: Columns,
    interval: Duration,
    stop: &AtomicBool,
    results: &Sender<ScanResult>,
) {
    while !stop.load(Ordering::Relaxed) {
        if results.send(scan(&query, &columns, stop)).is_err() {
            return;
        }
        thread::park_timeout(interval);
    }
}

fn scan(query: &Query, columns: &Columns, stop: &AtomicBool) -> ScanResult {
    let mut listeners = lsof::scan_unless_stopped(query, stop)?;
    if columns.contains(Column::Directory) {
        lsof::add_directories(&mut listeners, stop)?;
    }
    Ok(listeners)
}
