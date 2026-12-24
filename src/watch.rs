//! Keeps the list of listening ports on screen until the user quits.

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
use crate::listener::Query;
use crate::table::Columns;
use scanner::Scanner;
use view::View;

const INPUT_WAIT: Duration = Duration::from_millis(200);

pub fn run(query: Query, columns: Columns, interval: Duration) -> Result<(), Error> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Error::NotATerminal);
    }
    let stop = stop_on_signals()?;
    let scanner = Scanner::start(query, columns, interval, Arc::clone(&stop));
    let result = ratatui::try_init().and_then(|mut terminal| {
        refresh_until_quit(&mut terminal, View::new(query, columns, interval), &scanner, &stop)
    });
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

fn refresh_until_quit(
    terminal: &mut DefaultTerminal,
    mut view: View,
    scanner: &Scanner,
    stop: &AtomicBool,
) -> io::Result<()> {
    while !stop.load(Ordering::Relaxed) {
        if let Some(result) = scanner.latest() {
            view.update(result);
        }
        terminal.draw(|frame| view.draw(frame))?;
        if !event::poll(INPUT_WAIT)? {
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if is_quit(key) {
                return Ok(());
            }
            view.handle_key(key.code);
        }
    }
    Ok(())
}

fn is_quit(key: KeyEvent) -> bool {
    let is_ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    is_ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
}
