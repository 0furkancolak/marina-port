//! Keeps the list of listening ports on screen until the user quits.

mod closer;
mod rows;
mod scanner;
mod view;

use std::io::{self, IsTerminal};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::error::Error;
use crate::listener::{Endpoint, Listener, Query};
use crate::table::Columns;
use closer::Closer;
use scanner::Scanner;
use view::{Action, View};

const INPUT_WAIT: Duration = Duration::from_millis(200);
const STILL_CLOSING: &str = "Still waiting for the previous process to close.";

/// The screen together with the threads that feed it.
struct Session {
    query: Query,
    view: View,
    scanner: Scanner,
    closer: Closer,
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
        closer: Closer::new(Arc::clone(&stop)),
        query,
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

impl Session {
    fn run_until_quit(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.stop.load(Ordering::Relaxed) {
            self.collect_results();
            terminal.draw(|frame| self.view.draw(frame))?;
            if !event::poll(INPUT_WAIT)? {
                continue;
            }
            let Event::Key(key) = event::read()? else { continue };
            let action = if is_ctrl_c(key) { Action::Quit } else { self.view.handle_key(key.code) };
            match action {
                Action::None => {}
                Action::Quit => return Ok(()),
                Action::Close(listener) => self.close(listener),
            }
        }
        Ok(())
    }

    fn collect_results(&mut self) {
        if let Some(result) = self.scanner.latest() {
            self.view.update(result);
        }
        if let Some(result) = self.closer.take_result() {
            self.view.show_close_result(result);
            self.scanner.scan_soon();
        }
    }

    fn close(&mut self, listener: Listener) {
        if self.closer.is_busy() {
            return self.view.show_notice(STILL_CLOSING);
        }
        self.view.show_notice(format!("Closing {}...", listener.owner));
        let endpoint = Endpoint { protocol: self.query.protocol, port: listener.port };
        self.closer.start(endpoint, listener.owner);
    }
}

fn is_ctrl_c(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}
