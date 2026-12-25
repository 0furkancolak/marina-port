use std::cmp::Ordering;
use std::time::Instant;

use ratatui::crossterm::event::KeyCode;
use ratatui::widgets::TableState;

use super::changes::Changes;
use crate::listener::Listener;
use crate::table::{Column, Columns};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
enum Direction {
    Ascending,
    Descending,
}

/// The listeners that pass the filter, which of them are on the screen, and which one is selected.
pub struct Rows {
    columns: Columns,
    /// `None` until the first scan, whose listeners are not news.
    listeners: Option<Vec<Listener>>,
    changes: Changes,
    sort_column: Column,
    direction: Direction,
    filter: String,
    pub table_state: TableState,
    /// How many rows fitted on the screen the last time it was drawn.
    page_rows: usize,
}

impl Rows {
    pub fn new(columns: Columns) -> Self {
        Rows {
            columns,
            listeners: None,
            changes: Changes::default(),
            sort_column: Column::Port,
            direction: Direction::Ascending,
            filter: String::new(),
            table_state: TableState::default(),
            page_rows: 0,
        }
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Forgets the listeners, but not how to filter and sort them.
    pub fn clear(&mut self) {
        self.listeners = None;
        self.changes = Changes::default();
        self.table_state = TableState::default();
    }

    /// In the chosen order. Without a filter this is everything.
    pub fn matching(&self) -> Vec<&Listener> {
        let filter = self.filter.to_lowercase();
        let matches = |cell: &String| cell.to_lowercase().contains(&filter);
        let passes = |listener: &&Listener| self.columns.cells(listener).iter().any(matches);
        let mut matching: Vec<_> = self.all().iter().filter(passes).collect();
        matching.sort_by(|a, b| self.compare(a, b));
        matching
    }

    fn all(&self) -> &[Listener] {
        self.listeners.as_deref().unwrap_or_default()
    }

    fn compare(&self, a: &Listener, b: &Listener) -> Ordering {
        let ascending = match self.sort_column {
            Column::Port => a.port.cmp(&b.port),
            Column::Pid => a.owner.pid.cmp(&b.owner.pid),
            column => column.cell(a).to_lowercase().cmp(&column.cell(b).to_lowercase()),
        };
        match self.direction {
            Direction::Ascending => ascending,
            Direction::Descending => ascending.reverse(),
        }
    }

    pub fn sort_by_next_column(&mut self) {
        let next = self.columns.iter().skip_while(|&column| column != self.sort_column).nth(1);
        self.change_keeping_selection(|rows| rows.sort_column = next.unwrap_or(Column::Port));
    }

    pub fn reverse(&mut self) {
        self.change_keeping_selection(|rows| {
            rows.direction = match rows.direction {
                Direction::Ascending => Direction::Descending,
                Direction::Descending => Direction::Ascending,
            }
        });
    }

    /// `None` for the usual order, which needs no explanation.
    pub fn describe_order(&self) -> Option<String> {
        let column = self.sort_column.header();
        match (self.sort_column, self.direction) {
            (Column::Port, Direction::Ascending) => None,
            (_, Direction::Ascending) => Some(format!("by {column}")),
            (_, Direction::Descending) => Some(format!("by {column} reversed")),
        }
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    /// True when the filter, rather than the system, is why the list is empty.
    pub fn are_all_hidden(&self) -> bool {
        !self.all().is_empty() && self.matching().is_empty()
    }

    pub fn selected(&self) -> Option<&Listener> {
        let index = self.table_state.selected()?;
        let matching = self.matching();
        // "Select the last row" is stored as a huge index until the next time the table is drawn.
        matching.get(index.min(matching.len().saturating_sub(1))).copied()
    }

    pub fn replace(&mut self, listeners: Vec<Listener>) {
        if let Some(before) = &self.listeners {
            self.changes.record(before, &listeners, Instant::now());
        }
        self.change_keeping_selection(|rows| rows.listeners = Some(listeners));
    }

    pub fn set_filter(&mut self, filter: String) {
        self.change_keeping_selection(|rows| rows.filter = filter);
    }

    /// The selection belongs to a process and not to a position, so it moves along with its row.
    fn change_keeping_selection(&mut self, change: impl FnOnce(&mut Self)) {
        let selected = self.selected().cloned();
        change(self);
        let Some(selected) = selected else { return };
        let new_index = self.matching().iter().position(|listener| listener.is_same_socket(&selected));
        if new_index.is_some() {
            self.table_state.select(new_index);
        }
    }

    pub fn navigate(&mut self, key: KeyCode) {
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

    /// Call before drawing. ratatui itself allows the view to start at the last row and leave the
    /// screen nearly empty.
    pub fn fit_to_page(&mut self, page_rows: usize) {
        self.page_rows = page_rows;
        let last_page_start = self.matching().len().saturating_sub(page_rows);
        *self.table_state.offset_mut() = self.table_state.offset().min(last_page_start);
    }

    /// Which rows are on screen, or `None` when all of them are.
    pub fn visible_range(&self) -> Option<String> {
        let total = self.matching().len();
        if total <= self.page_rows {
            return None;
        }
        let hidden_above = self.table_state.offset();
        let last = (hidden_above + self.page_rows).min(total);
        Some(format!("rows {}-{last} of {total}", hidden_above + 1))
    }
}
