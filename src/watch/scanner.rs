use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::error::Error;
use crate::listener::{Listener, Protocol, Query};
use crate::sockets;
use crate::table::{Column, Columns};

pub type ScanResult = Result<Vec<Listener>, Error>;

pub struct Scan {
    pub protocol: Protocol,
    pub result: ScanResult,
}

enum Request {
    ScanNow,
    Switch(Protocol),
}

/// Scans on its own thread, so a slow scan never blocks the keyboard.
/// Dropping it ends the thread together with any scan that is still running.
pub struct Scanner {
    scans: Receiver<Scan>,
    /// Hanging up ends the thread, so this is only `None` while dropping.
    requests: Option<Sender<Request>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Scanner {
    pub fn start(query: Query, columns: Columns, interval: Duration, stop: Arc<AtomicBool>) -> Self {
        let (scan_sender, scans) = mpsc::channel();
        let (request_sender, requests) = mpsc::channel();
        let worker =
            Worker { query, columns, interval, stop: Arc::clone(&stop), scans: scan_sender, requests };
        let thread = thread::spawn(move || worker.run());
        Scanner { scans, requests: Some(request_sender), stop, thread: Some(thread) }
    }

    /// Scans now instead of at the end of the interval.
    pub fn scan_soon(&self) {
        self.request(Request::ScanNow);
    }

    /// Scans of the old protocol may still arrive after this.
    pub fn switch_to(&self, protocol: Protocol) {
        self.request(Request::Switch(protocol));
    }

    fn request(&self, request: Request) {
        if let Some(requests) = &self.requests {
            // It only fails when the thread is gone, and then no scan will come anyway.
            let _ = requests.send(request);
        }
    }

    pub fn latest(&self) -> Option<Scan> {
        self.scans.try_iter().last()
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            // A panic in the thread has already been printed, and there is nothing left to clean up.
            let _ = thread.join();
        }
    }
}

struct Worker {
    query: Query,
    columns: Columns,
    interval: Duration,
    stop: Arc<AtomicBool>,
    scans: Sender<Scan>,
    requests: Receiver<Request>,
}

impl Worker {
    fn run(mut self) {
        while !self.stop.load(Ordering::Relaxed) {
            let scan = Scan { protocol: self.query.protocol, result: self.scan() };
            if self.scans.send(scan).is_err() {
                return;
            }
            match self.requests.recv_timeout(self.interval) {
                Ok(Request::Switch(protocol)) => self.query.protocol = protocol,
                Ok(Request::ScanNow) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn scan(&self) -> ScanResult {
        let mut listeners = sockets::scan_unless_stopped(&self.query, &self.stop)?;
        if self.columns.contains(Column::Directory) {
            sockets::add_directories(&mut listeners, &self.stop)?;
        }
        Ok(listeners)
    }
}
