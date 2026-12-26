use std::io::{self, Write};

use crate::listener::{Exposure, Listener, Query};
use crate::service::usual_service;

#[cfg(test)]
mod tests;

/// Shown for a user or directory that the system did not tell.
const UNKNOWN: &str = "-";

/// In the order in which they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Column {
    Port,
    Pid,
    Process,
    User,
    Address,
    Directory,
    Notes,
}

impl Column {
    pub fn header(self) -> &'static str {
        match self {
            Column::Port => "PORT",
            Column::Pid => "PID",
            Column::Process => "PROCESS",
            Column::User => "USER",
            Column::Address => "ADDRESS",
            Column::Directory => "DIRECTORY",
            Column::Notes => "NOTES",
        }
    }

    pub fn cell(self, listener: &Listener) -> String {
        match self {
            Column::Port => listener.port.to_string(),
            Column::Pid => listener.owner.pid.to_string(),
            Column::Process => listener.owner.command.clone(),
            Column::User => or_unknown(&listener.user),
            Column::Address => listener.address.clone(),
            Column::Directory => or_unknown(&listener.directory),
            Column::Notes => notes(listener),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Columns(Vec<Column>);

impl Columns {
    pub fn basic() -> Self {
        Columns(vec![Column::Port, Column::Pid, Column::Process, Column::Address])
    }

    pub fn add_wide(&mut self) {
        self.add(&[Column::User, Column::Directory]);
    }

    pub fn add_notes(&mut self) {
        self.add(&[Column::Notes]);
    }

    fn add(&mut self, columns: &[Column]) {
        self.0.extend(columns);
        self.0.sort_unstable();
        self.0.dedup();
    }

    pub fn contains(&self, column: Column) -> bool {
        self.0.contains(&column)
    }

    pub fn iter(&self) -> impl Iterator<Item = Column> {
        self.0.iter().copied()
    }

    pub fn headers(&self) -> Vec<String> {
        self.iter().map(|column| column.header().to_owned()).collect()
    }

    /// One row, in the order of `headers`.
    pub fn cells(&self, listener: &Listener) -> Vec<String> {
        self.iter().map(|column| column.cell(listener)).collect()
    }
}

pub fn or_unknown(value: &Option<String>) -> String {
    value.clone().unwrap_or_else(|| UNKNOWN.to_owned())
}

/// What usually runs on the port, and whether other machines may reach it.
fn notes(listener: &Listener) -> String {
    let exposed = listener.is_exposed().then_some("exposed");
    let notes: Vec<_> = usual_service(listener.port).into_iter().chain(exposed).collect();
    notes.join(", ")
}

pub fn print(
    out: &mut impl Write,
    listeners: &[Listener],
    query: &Query,
    columns: &Columns,
) -> io::Result<()> {
    if listeners.is_empty() {
        return writeln!(out, "{}", empty_message(query));
    }
    let rows = listeners.iter().map(|listener| columns.cells(listener)).collect();
    print_rows(out, columns.headers(), rows)
}

/// Every row must have as many cells as there are headers.
pub fn print_rows(out: &mut impl Write, headers: Vec<String>, rows: Vec<Vec<String>>) -> io::Result<()> {
    let mut lines = vec![headers];
    lines.extend(rows);
    let widths = column_widths(&lines);
    for line in lines {
        let padded: Vec<_> =
            line.iter().zip(&widths).map(|(cell, &width)| format!("{cell:<width$}")).collect();
        writeln!(out, "{}", padded.join("  ").trim_end())?;
    }
    Ok(())
}

pub fn empty_message(query: &Query) -> String {
    let process = match &query.process {
        Some(name) => format!("process matching {name:?}"),
        None => "process".to_owned(),
    };
    let exposed = match query.exposure {
        Exposure::ExposedOnly => " and is exposed",
        Exposure::Any => "",
    };
    let ports = match &query.ports {
        Some(ports) => ports.describe(query.protocol),
        None => format!("a {} port", query.protocol),
    };
    format!("No visible {process} listens on {ports}{exposed}.")
}

pub fn column_widths(rows: &[Vec<String>]) -> Vec<usize> {
    let column_count = rows.first().map_or(0, Vec::len);
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or(0);
    (0..column_count).map(width).collect()
}
