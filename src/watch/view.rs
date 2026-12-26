use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Cell, Paragraph, Row, Table};

use super::closer::CloseResult;
use super::panel::{DetailsResult, Panel};
use super::rows::Rows;
use super::scanner::ScanResult;
use crate::error::Error;
use crate::listener::{Exposure, Listener, Protocol, Query};
use crate::os::{self, FIRST_SIGNAL, STRONGEST_SIGNAL, Signal};
use crate::table::{self, Column, Columns};

#[cfg(test)]
mod tests;

const HEADER_ROWS: u16 = 1;
const MAX_FILTER_CHARS: usize = 100;
const KEY_HELP: &str =
    "q: quit  x: close  /: filter  i: info  s: sort  r: reverse  u: TCP/UDP  Up/Down: move";
const NO_ROW_SELECTED: &str = "Select a row with Up or Down first.";
const NOT_A_SURVIVOR: &str = "Close it with x first. X is for a process that survived that.";
const FORCE_HINT: &str = "Press X for SIGKILL:";
const CANCELLED: &str = "Cancelled, no signal was sent.";

/// What the last key asks the caller to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    /// The user has confirmed that this process should be closed.
    Close(Listener),
    /// The same with SIGKILL, for a process that survived SIGTERM.
    ForceClose(Listener),
    SwitchProtocol(Protocol),
}

/// What the next key means.
enum Mode {
    Browse,
    EditFilter,
    ConfirmClose(Listener),
    ConfirmForceClose(Listener),
}

pub struct View {
    query: Query,
    columns: Columns,
    interval: Duration,
    rows: Rows,
    mode: Mode,
    last_success: Option<Instant>,
    problem: Option<String>,
    /// The process that SIGTERM did not end, the only one that may get SIGKILL.
    survivor: Option<Listener>,
    panel: Panel,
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
            survivor: None,
            panel: Panel::new(interval),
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

    /// Only offers it. Asking right away could catch a `y` that was meant for something else.
    pub fn offer_force_close(&mut self, survivor: Listener, error: &Error) {
        self.show_notice(format!("{FORCE_HINT} {error}"));
        self.survivor = Some(survivor);
    }

    pub fn protocol(&self) -> Protocol {
        self.query.protocol
    }

    /// The listener whose details should be looked up now.
    pub fn wanted_details(&self) -> Option<&Listener> {
        self.rows.selected().filter(|listener| self.panel.needs(listener))
    }

    pub fn show_details(&mut self, listener: Listener, result: DetailsResult) {
        self.panel.show(listener, result);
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
            Mode::ConfirmClose(listener) => self.answer(key, Action::Close(listener)),
            Mode::ConfirmForceClose(listener) => self.answer(key, Action::ForceClose(listener)),
        }
    }

    fn browse(&mut self, key: KeyCode) -> Action {
        match key {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Esc if self.rows.filter().is_empty() => return Action::Quit,
            KeyCode::Esc => self.rows.set_filter(String::new()),
            KeyCode::Char('/') => self.mode = Mode::EditFilter,
            KeyCode::Char('x') => self.ask_to_close(),
            KeyCode::Char('X') => self.ask_to_force_close(),
            KeyCode::Char('i') => self.panel.toggle(),
            KeyCode::Char('s') => self.rows.sort_by_next_column(),
            KeyCode::Char('r') => self.rows.reverse(),
            KeyCode::Char('u') => return self.switch_protocol(),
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

    fn ask_to_force_close(&mut self) {
        let is_survivor = |listener: &&Listener| {
            self.survivor.as_ref().is_some_and(|survivor| survivor.is_same_socket(listener))
        };
        match self.rows.selected().filter(is_survivor).cloned() {
            Some(listener) => self.mode = Mode::ConfirmForceClose(listener),
            None => self.show_notice(NOT_A_SURVIVOR),
        }
    }

    fn answer(&mut self, key: KeyCode, confirmed: Action) -> Action {
        if matches!(key, KeyCode::Char('y' | 'Y')) {
            return confirmed;
        }
        self.show_notice(CANCELLED);
        Action::None
    }

    fn switch_protocol(&mut self) -> Action {
        self.query.protocol = match self.query.protocol {
            Protocol::Tcp => Protocol::Udp,
            Protocol::Udp => Protocol::Tcp,
        };
        self.rows.clear();
        self.last_success = None;
        self.problem = None;
        self.survivor = None;
        Action::SwitchProtocol(self.query.protocol)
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
        let panel_height = self.panel.height(frame.area().height);
        let [title, body, panel, status, bottom] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(panel_height),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        frame.render_widget(Line::from(self.title()).bold(), title);
        self.draw_listeners(frame, body);
        frame.render_widget(self.panel.content(self.rows.selected()), panel);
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
        let order = self.rows.describe_order().map(|order| format!(", {order}")).unwrap_or_default();
        let filter = match self.rows.filter() {
            "" => String::new(),
            filter => format!(", filter {filter:?}"),
        };
        format!("marina-port: {scope}, every {} s{order}{filter}", self.interval.as_secs())
    }

    fn draw_listeners(&mut self, frame: &mut Frame, area: Rect) {
        self.rows.fit_to_page(usize::from(area.height.saturating_sub(HEADER_ROWS)));
        let matching = self.rows.matching();
        if matching.is_empty() {
            return frame.render_widget(Paragraph::new(self.empty_message()), area);
        }
        let mut cells = vec![self.columns.headers()];
        cells.extend(matching.iter().map(|listener| self.columns.cells(listener)));
        let widths = table::column_widths(&cells).into_iter().map(|width| Constraint::Length(width as u16));
        let rows: Vec<_> = matching.into_iter().map(|listener| self.row(listener)).collect();
        let table = Table::new(rows, widths)
            .header(Row::new(self.columns.headers()).bold())
            .column_spacing(2)
            .row_highlight_style(Style::new().reversed());
        frame.render_stateful_widget(table, area, &mut self.rows.table_state);
    }

    /// New listeners are green, and the address of an exposed one is yellow.
    fn row(&self, listener: &Listener) -> Row<'static> {
        let cell = |column: Column| {
            let cell = Cell::from(column.cell(listener));
            if column == Column::Address && listener.is_exposed() { cell.yellow() } else { cell }
        };
        let row = Row::new(self.columns.iter().map(cell));
        if self.rows.changes().is_new(listener, Instant::now()) { row.green() } else { row }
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
        let style = freshness.style;
        let closed = self.rows.changes().describe_closed(Instant::now());
        let parts = [self.rows.visible_range(), Some(freshness.to_string()), closed];
        Line::from(parts.into_iter().flatten().collect::<Vec<_>>().join(", ")).style(style)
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
            Mode::ConfirmClose(listener) => question(FIRST_SIGNAL, listener),
            Mode::ConfirmForceClose(listener) => question(STRONGEST_SIGNAL, listener),
            Mode::EditFilter => {
                Line::from(format!("Filter: {}_   Enter: keep   Esc: clear", self.rows.filter()))
            }
            Mode::Browse => self.notice.clone().unwrap_or_else(|| Line::from(KEY_HELP).dim()),
        }
    }
}

fn question(signal: Signal, listener: &Listener) -> Line<'static> {
    let question = format!("{} {}, port {}?", os::request(signal), listener.owner, listener.port);
    Line::from(format!("{question} y: yes, any other key: no")).yellow()
}
