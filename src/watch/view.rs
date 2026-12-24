use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Row, Table, TableState};

use super::scanner::ScanResult;
use crate::listener::Listener;
use crate::table;

#[cfg(test)]
mod tests;

const KEY_HELP: &str = "Up/Down: move   q: quit";

pub struct View {
    port: Option<u16>,
    interval: Duration,
    listeners: Vec<Listener>,
    last_success: Option<Instant>,
    problem: Option<String>,
    table_state: TableState,
}

impl View {
    pub fn new(port: Option<u16>, interval: Duration) -> Self {
        View {
            port,
            interval,
            listeners: Vec::new(),
            last_success: None,
            problem: None,
            table_state: TableState::default(),
        }
    }

    /// A failed scan keeps the previous list, and the status line says that it is old.
    pub fn update(&mut self, result: ScanResult) {
        match result {
            Ok(listeners) => {
                self.listeners = listeners;
                self.last_success = Some(Instant::now());
                self.problem = None;
            }
            Err(error) => self.problem = Some(error.to_string()),
        }
    }

    pub fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Down | KeyCode::Char('j') => self.table_state.select_next(),
            KeyCode::Up | KeyCode::Char('k') => self.table_state.select_previous(),
            _ => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let [title, body, status, help] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        frame.render_widget(Line::from(self.title()).bold(), title);
        self.draw_listeners(frame, body);
        frame.render_widget(self.status(), status);
        frame.render_widget(Line::from(KEY_HELP).dim(), help);
    }

    fn title(&self) -> String {
        let scope = self.port.map_or("listening TCP ports".to_owned(), |port| format!("TCP port {port}"));
        format!("marina-port: {scope}, every {} s", self.interval.as_secs())
    }

    fn draw_listeners(&mut self, frame: &mut Frame, area: Rect) {
        if self.listeners.is_empty() {
            let message =
                if self.last_success.is_some() { table::empty_message(self.port) } else { String::new() };
            frame.render_widget(Paragraph::new(message), area);
            return;
        }
        let rows: Vec<_> = self.listeners.iter().map(table::cells).collect();
        let widths = table::column_widths(&rows).map(|width| Constraint::Length(width as u16));
        let table = Table::new(rows.into_iter().map(Row::new), widths)
            .header(Row::new(table::HEADERS).bold())
            .column_spacing(2)
            .row_highlight_style(Style::new().reversed());
        frame.render_stateful_widget(table, area, &mut self.table_state);
    }

    fn status(&self) -> Line<'static> {
        let age = self.last_success.map(|at| format!("updated {} s ago", at.elapsed().as_secs()));
        match (&self.problem, age) {
            (None, None) => Line::from("scanning..."),
            (None, Some(age)) => Line::from(age),
            (Some(problem), None) => Line::from(problem.clone()).red(),
            (Some(problem), Some(age)) => Line::from(format!("{problem} (list {age})")).red(),
        }
    }
}
