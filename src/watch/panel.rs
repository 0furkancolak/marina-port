use std::time::{Duration, Instant};

use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::error::Error;
use crate::info::Details;
use crate::listener::Listener;

pub type DetailsResult = Result<Details, Error>;

const LABEL_WIDTH: usize = 13;
const FULL_HEIGHT: u16 = 9;

/// The lines around the list, and a list that is still useful.
const MIN_OTHER_LINES: u16 = 7;

/// Describes the selected process below the list.
pub struct Panel {
    is_open: bool,
    /// Uptime and memory are looked up again after this time.
    max_age: Duration,
    shown: Option<Shown>,
}

struct Shown {
    listener: Listener,
    lines: Vec<Line<'static>>,
    at: Instant,
}

impl Panel {
    pub fn new(max_age: Duration) -> Self {
        Panel { is_open: false, max_age, shown: None }
    }

    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }

    pub fn needs(&self, listener: &Listener) -> bool {
        let is_current =
            |shown: &Shown| shown.listener.is_same_socket(listener) && shown.at.elapsed() < self.max_age;
        self.is_open && !self.shown.as_ref().is_some_and(is_current)
    }

    pub fn show(&mut self, listener: Listener, result: DetailsResult) {
        let lines = match result {
            Ok(details) => {
                let line = |(label, value)| Line::from(format!("{label:<LABEL_WIDTH$}{value}"));
                details.lines().into_iter().map(line).collect()
            }
            Err(error) => vec![Line::from(error.to_string()).red()],
        };
        self.shown = Some(Shown { listener, lines, at: Instant::now() });
    }

    pub fn height(&self, screen_height: u16) -> u16 {
        if self.is_open { FULL_HEIGHT.min(screen_height.saturating_sub(MIN_OTHER_LINES)) } else { 0 }
    }

    pub fn content(&self, selected: Option<&Listener>) -> Paragraph<'static> {
        let mut lines = vec![Line::from("Selected process").bold()];
        let shown = self.shown.as_ref();
        match (selected, shown.filter(|shown| selected.is_some_and(|it| it.is_same_socket(&shown.listener))))
        {
            (None, _) => lines.push(Line::from("Select a row with Up or Down.")),
            (Some(_), None) => lines.push(Line::from("Looking it up...")),
            (Some(_), Some(shown)) => lines.extend(shown.lines.iter().cloned()),
        }
        Paragraph::new(lines)
    }
}
