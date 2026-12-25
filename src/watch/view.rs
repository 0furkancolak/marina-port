use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Row, Table};

use super::closer::CloseResult;
use super::rows::Rows;
use super::scanner::ScanResult;
use crate::listener::{Exposure, Listener, Query};
use crate::table::{self, Columns};

#[cfg(test)]
mod tests;

const HEADER_ROWS: u16 = 1;
const MAX_FILTER_CHARS: usize = 100;
const KEY_HELP: &str = "q: quit   x: close   /: filter   Up/Down, PgUp/PgDn, Home/End: move";
const NO_ROW_SELECTED: &str = "Select a row with Up or Down first.";
const CANCELLED: &str = "Cancelled, no signal was sent.";

/// What the last key asks the caller to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    /// The user has confirmed that this process should be closed.
    Close(Listener),
}

/// What the next key means.
enum Mode {
    Browse,
    EditFilter,
    ConfirmClose(Listener),
}

pub struct View {
    query: Query,
    columns: Columns,
    interval: Duration,
    rows: Rows,
    mode: Mode,
    last_success: Option<Instant>,
    problem: Option<String>,
    /// Shown until the next key.
    notice: Option<Line<'static>>,
}

impl View {
    pub fn new(query: Query, columns: Columns, interval: Duration) -> Self {
        View {
            query,
            rows: Rows::new(columns.clone()),
            columns,
            interval,
            mode: Mode::Browse,
            last_success: None,
            problem: None,
            notice: None,
        }
    }

    /// A failed scan keeps the previous list, and the status line says that it is old.
    pub fn update(&mut self, result: ScanResult) {
        match result {
            Ok(listeners) => {
                self.rows.replace(listeners);
                self.last_success = Some(Instant::now());
                self.problem = None;
            }
            Err(error) => self.problem = Some(error.to_string()),
        }
    }

    pub fn show_close_result(&mut self, result: CloseResult) {
        self.notice = Some(match result {
            Ok(message) => Line::from(message).green(),
            Err(error) => Line::from(error.to_string()).red(),
        });
    }

    pub fn show_notice(&mut self, message: impl Into<String>) {
        self.notice = Some(Line::from(message.into()));
    }

    pub fn handle_key(&mut self, key: KeyCode) -> Action {
        self.notice = None;
        match std::mem::replace(&mut self.mode, Mode::Browse) {
            Mode::Browse => self.browse(key),
            Mode::EditFilter => {
                self.edit_filter(key);
                Action::None
            }
            Mode::ConfirmClose(listener) => self.answer(key, listener),
        }
    }

    fn browse(&mut self, key: KeyCode) -> Action {
        match key {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Esc if self.rows.filter().is_empty() => return Action::Quit,
            KeyCode::Esc => self.rows.set_filter(String::new()),
            KeyCode::Char('/') => self.mode = Mode::EditFilter,
            KeyCode::Char('x') => self.ask_to_close(),
            _ => self.rows.navigate(key),
        }
        Action::None
    }

    fn ask_to_close(&mut self) {
        match self.rows.selected().cloned() {
            Some(listener) => self.mode = Mode::ConfirmClose(listener),
            None => self.show_notice(NO_ROW_SELECTED),
        }
    }

    fn answer(&mut self, key: KeyCode, listener: Listener) -> Action {
        if matches!(key, KeyCode::Char('y' | 'Y')) {
            return Action::Close(listener);
        }
        self.show_notice(CANCELLED);
        Action::None
    }

    fn edit_filter(&mut self, key: KeyCode) {
        let mut filter = self.rows.filter().to_owned();
        match key {
            KeyCode::Enter => return,
            KeyCode::Esc => return self.rows.set_filter(String::new()),
            KeyCode::Backspace => {
                filter.pop();
            }
            KeyCode::Char(c) if filter.chars().count() < MAX_FILTER_CHARS => filter.push(c),
            KeyCode::Char(_) => {}
            _ => self.rows.navigate(key),
        }
        self.rows.set_filter(filter);
        self.mode = Mode::EditFilter;
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let [title, body, status, bottom] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        frame.render_widget(Line::from(self.title()).bold(), title);
        self.draw_listeners(frame, body);
        frame.render_widget(self.status(), status);
        frame.render_widget(self.bottom_line(), bottom);
    }

    fn title(&self) -> String {
        let mut scope = match &self.query.ports {
            Some(ports) => ports.describe(self.query.protocol),
            None => format!("listening {} ports", self.query.protocol),
        };
        if let Some(process) = &self.query.process {
            scope += &format!(", process {process:?}");
        }
        if self.query.exposure == Exposure::ExposedOnly {
            scope += ", exposed only";
        }
        let filter = match self.rows.filter() {
            "" => String::new(),
            filter => format!(", filter {filter:?}"),
        };
        format!("marina-port: {scope}, every {} s{filter}", self.interval.as_secs())
    }

    fn draw_listeners(&mut self, frame: &mut Frame, area: Rect) {
        self.rows.fit_to_page(usize::from(area.height.saturating_sub(HEADER_ROWS)));
        let matching = self.rows.matching();
        if matching.is_empty() {
            return frame.render_widget(Paragraph::new(self.empty_message()), area);
        }
        let mut cells = vec![self.columns.headers()];
        cells.extend(matching.into_iter().map(|listener| self.columns.cells(listener)));
        let widths = table::column_widths(&cells).into_iter().map(|width| Constraint::Length(width as u16));
        let headers = Row::new(cells.remove(0));
        let table = Table::new(cells.into_iter().map(Row::new), widths)
            .header(headers.bold())
            .column_spacing(2)
            .row_highlight_style(Style::new().reversed());
        frame.render_stateful_widget(table, area, &mut self.rows.table_state);
    }

    fn empty_message(&self) -> String {
        if self.rows.are_all_hidden() {
            "No row matches the filter.".to_owned()
        } else if self.last_success.is_some() {
            table::empty_message(&self.query)
        } else {
            String::new()
        }
    }

    fn status(&self) -> Line<'static> {
        let freshness = self.freshness();
        match self.rows.visible_range() {
            Some(range) => Line::from(format!("{range}, {freshness}")).style(freshness.style),
            None => freshness,
        }
    }

    fn freshness(&self) -> Line<'static> {
        let age = self.last_success.map(|at| format!("updated {} s ago", at.elapsed().as_secs()));
        match (&self.problem, age) {
            (None, None) => Line::from("scanning..."),
            (None, Some(age)) => Line::from(age),
            (Some(problem), None) => Line::from(problem.clone()).red(),
            (Some(problem), Some(age)) => Line::from(format!("{problem} (list {age})")).red(),
        }
    }

    fn bottom_line(&self) -> Line<'static> {
        match &self.mode {
            Mode::ConfirmClose(listener) => {
                let question = format!("Send SIGTERM to {}, port {}?", listener.owner, listener.port);
                Line::from(format!("{question} y: yes, any other key: no")).yellow()
            }
            Mode::EditFilter => {
                Line::from(format!("Filter: {}_   Enter: keep   Esc: clear", self.rows.filter()))
            }
            Mode::Browse => self.notice.clone().unwrap_or_else(|| Line::from(KEY_HELP).dim()),
        }
    }
}
