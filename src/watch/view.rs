use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Row, Table, TableState};

use super::scanner::ScanResult;
use crate::listener::{Listener, Query};
use crate::table::{self, Columns};

#[cfg(test)]
mod tests;

const HEADER_ROWS: u16 = 1;
const KEY_HELP: &str = "q: quit   Up/Down, PgUp/PgDn, Home/End: move";

pub struct View {
    query: Query,
    columns: Columns,
    interval: Duration,
    listeners: Vec<Listener>,
    last_success: Option<Instant>,
    problem: Option<String>,
    table_state: TableState,
    /// How many listeners fitted on the screen the last time it was drawn.
    page_rows: usize,
}

impl View {
    pub fn new(query: Query, columns: Columns, interval: Duration) -> Self {
        View {
            query,
            columns,
            interval,
            listeners: Vec::new(),
            last_success: None,
            problem: None,
            table_state: TableState::default(),
            page_rows: 0,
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
            KeyCode::PageDown => self.page_down(),
            KeyCode::PageUp => self.page_up(),
            KeyCode::Home => self.table_state.select_first(),
            KeyCode::End => self.table_state.select_last(),
            _ => {}
        }
    }

    /// Moves the view together with the selection, which alone would only pull the view along once it
    /// left the screen. Drawing keeps both inside the list.
    fn page_down(&mut self) {
        let step = self.page_step();
        *self.table_state.offset_mut() = self.table_state.offset().saturating_add(step.into());
        self.table_state.scroll_down_by(step);
    }

    fn page_up(&mut self) {
        let step = self.page_step();
        *self.table_state.offset_mut() = self.table_state.offset().saturating_sub(step.into());
        self.table_state.scroll_up_by(step);
    }

    fn page_step(&self) -> u16 {
        u16::try_from(self.page_rows).unwrap_or(u16::MAX).max(1)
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
        let scope = match self.query {
            Query { protocol, port: Some(port) } => format!("{protocol} port {port}"),
            Query { protocol, port: None } => format!("listening {protocol} ports"),
        };
        format!("marina-port: {scope}, every {} s", self.interval.as_secs())
    }

    fn draw_listeners(&mut self, frame: &mut Frame, area: Rect) {
        self.page_rows = usize::from(area.height.saturating_sub(HEADER_ROWS));
        if self.listeners.is_empty() {
            let message =
                if self.last_success.is_some() { table::empty_message(self.query) } else { String::new() };
            frame.render_widget(Paragraph::new(message), area);
            return;
        }
        // ratatui itself allows the view to start at the last row and leave the screen nearly empty.
        let last_page_start = self.listeners.len().saturating_sub(self.page_rows);
        *self.table_state.offset_mut() = self.table_state.offset().min(last_page_start);

        let mut rows = vec![self.columns.headers()];
        rows.extend(self.listeners.iter().map(|listener| self.columns.cells(listener)));
        let widths = table::column_widths(&rows).into_iter().map(|width| Constraint::Length(width as u16));
        let headers = Row::new(rows.remove(0));
        let table = Table::new(rows.into_iter().map(Row::new), widths)
            .header(headers.bold())
            .column_spacing(2)
            .row_highlight_style(Style::new().reversed());
        frame.render_stateful_widget(table, area, &mut self.table_state);
    }

    fn status(&self) -> Line<'static> {
        let freshness = self.freshness();
        match self.visible_range() {
            Some(range) => Line::from(format!("{range}, {freshness}")).style(freshness.style),
            None => freshness,
        }
    }

    /// Which rows are on screen, or `None` when all of them are.
    fn visible_range(&self) -> Option<String> {
        let total = self.listeners.len();
        if total <= self.page_rows {
            return None;
        }
        let hidden_above = self.table_state.offset();
        let last = (hidden_above + self.page_rows).min(total);
        Some(format!("rows {}-{last} of {total}", hidden_above + 1))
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
}
