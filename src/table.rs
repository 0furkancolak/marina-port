use std::io::{self, Write};

use crate::listener::{Listener, Query};

#[cfg(test)]
mod tests;

/// Shown for a user or directory that `lsof` could not tell.
const UNKNOWN: &str = "-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    Basic,
    Wide,
}

impl Columns {
    pub fn headers(self) -> Vec<String> {
        let headers: &[&str] = match self {
            Columns::Basic => &["PORT", "PID", "PROCESS", "ADDRESS"],
            Columns::Wide => &["PORT", "PID", "PROCESS", "USER", "ADDRESS", "DIRECTORY"],
        };
        headers.iter().map(|&header| header.to_owned()).collect()
    }

    /// One row, in the order of `headers`.
    pub fn cells(self, listener: &Listener) -> Vec<String> {
        let port = listener.port.to_string();
        let pid = listener.owner.pid.to_string();
        let process = listener.owner.command.clone();
        let address = listener.address.clone();
        match self {
            Columns::Basic => vec![port, pid, process, address],
            Columns::Wide => {
                vec![port, pid, process, or_unknown(&listener.user), address, or_unknown(&listener.directory)]
            }
        }
    }
}

fn or_unknown(value: &Option<String>) -> String {
    value.clone().unwrap_or_else(|| UNKNOWN.to_owned())
}

pub fn print(out: &mut impl Write, listeners: &[Listener], query: Query, columns: Columns) -> io::Result<()> {
    if listeners.is_empty() {
        return writeln!(out, "{}", empty_message(query));
    }
    let mut rows = vec![columns.headers()];
    rows.extend(listeners.iter().map(|listener| columns.cells(listener)));
    let widths = column_widths(&rows);
    for row in rows {
        let padded: Vec<_> =
            row.iter().zip(&widths).map(|(cell, &width)| format!("{cell:<width$}")).collect();
        writeln!(out, "{}", padded.join("  ").trim_end())?;
    }
    Ok(())
}

pub fn empty_message(query: Query) -> String {
    let protocol = query.protocol;
    match query.port {
        Some(port) => format!("No visible process listens on {protocol} port {port}."),
        None => format!("No visible process listens on a {protocol} port."),
    }
}

pub fn column_widths(rows: &[Vec<String>]) -> Vec<usize> {
    let column_count = rows.first().map_or(0, Vec::len);
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or(0);
    (0..column_count).map(width).collect()
}
