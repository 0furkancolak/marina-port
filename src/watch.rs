//! Keeps the list of listening ports on screen until the user quits.

mod background;
mod changes;
mod closer;
mod panel;
mod rows;
mod scanner;
mod view;

use std::io::{self, IsTerminal};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use nix::sys::signal::Signal;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::error::Error;
use crate::info;
use crate::listener::{Endpoint, Listener, Query};
use crate::table::Columns;
use background::Background;
use closer::{Close, FinishedClose};
use panel::DetailsResult;
use scanner::Scanner;
use view::{Action, View};

const INPUT_WAIT: Duration = Duration::from_millis(200);
const STILL_CLOSING: &str = "Still waiting for the previous process to close.";

/// The screen together with the threads that feed it.
struct Session {
    view: View,
    scanner: Scanner,
    closer: Background<FinishedClose>,
    lookup: Background<(Listener, DetailsResult)>,
    stop: Arc<AtomicBool>,
}

pub fn run(query: Query, columns: Columns, interval: Duration) -> Result<(), Error> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Error::NotATerminal);
    }
    let stop = stop_on_signals()?;
    let mut session = Session {
        view: View::new(query.clone(), columns.clone(), interval),
        scanner: Scanner::start(query.clone(), columns, interval, Arc::clone(&stop)),
        closer: Background::new(Arc::clone(&stop)),
        lookup: Background::new(Arc::clone(&stop)),
        stop,
    };
    let result = ratatui::try_init().and_then(|mut terminal| session.run_until_quit(&mut terminal));
    ratatui::restore();
    Ok(result?)
}

/// Without this a signal would end the program with the terminal still in raw mode.
fn stop_on_signals() -> io::Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    Ok(stop)
}

/// Reads in a thread of its own, because reading from a closed terminal never returns.
/// The end of the program ends that thread.
fn read_events() -> Receiver<io::Result<Event>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        loop {
            let event = event::read();
            let has_failed = event.is_err();
            if sender.send(event).is_err() || has_failed {
                return;
            }
        }
    });
    receiver
}

impl Session {
    fn run_until_quit(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let events = read_events();
        while !self.stop.load(Ordering::Relaxed) {
            self.collect_results();
            terminal.draw(|frame| self.view.draw(frame))?;
            let event = match events.recv_timeout(INPUT_WAIT) {
                Ok(event) => event?,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            let Event::Key(key) = event else { continue };
            let action = if is_ctrl_c(key) { Action::Quit } else { self.view.handle_key(key.code) };
            match action {
                Action::None => {}
                Action::Quit => return Ok(()),
                Action::Close(listener) => self.close(listener, Signal::SIGTERM),
                Action::ForceClose(listener) => self.close(listener, Signal::SIGKILL),
                Action::SwitchProtocol(protocol) => self.scanner.switch_to(protocol),
            }
        }
        Ok(())
    }

    fn collect_results(&mut self) {
        let protocol = self.view.protocol();
        if let Some(scan) = self.scanner.latest().filter(|scan| scan.protocol == protocol) {
            self.view.update(scan.result);
        }
        if let Some(finished) = self.closer.take_result() {
            self.show_finished_close(finished);
            self.scanner.scan_soon();
        }
        if let Some((listener, result)) = self.lookup.take_result() {
            self.view.show_details(listener, result);
        }
        self.look_up_details();
    }

    fn show_finished_close(&mut self, finished: FinishedClose) {
        let is_on_screen = finished.request.endpoint.protocol == self.view.protocol();
        let may_force = finished.survived_sigterm() && is_on_screen;
        match finished.result {
            Err(error) if may_force => self.view.offer_force_close(finished.request.listener, &error),
            result => self.view.show_close_result(result),
        }
    }

    fn look_up_details(&mut self) {
        let Some(listener) = self.view.wanted_details().filter(|_| !self.lookup.is_busy()).cloned() else {
            return;
        };
        let protocol = self.view.protocol();
        self.lookup.start(move |stop| {
            let result = info::look_up_one(listener.clone(), protocol, stop);
            (listener, result)
        });
    }

    fn close(&mut self, listener: Listener, signal: Signal) {
        if self.closer.is_busy() {
            return self.view.show_notice(STILL_CLOSING);
        }
        self.view.show_notice(format!("Closing {}...", listener.owner));
        let endpoint = Endpoint { protocol: self.view.protocol(), port: listener.port };
        let request = Close { endpoint, listener, signal };
        self.closer.start(move |stop| closer::close(request, stop));
    }
}

fn is_ctrl_c(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}
