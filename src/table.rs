use std::io::{self, Write};

use crate::listener::Listener;

#[cfg(test)]
mod tests;

pub const HEADERS: [&str; 4] = ["PORT", "PID", "PROCESS", "ADDRESS"];

pub fn print(out: &mut impl Write, listeners: &[Listener], port: Option<u16>) -> io::Result<()> {
    if listeners.is_empty() {
        return writeln!(out, "{}", empty_message(port));
    }
    let rows: Vec<_> = listeners.iter().map(cells).collect();
    let [port_width, pid_width, process_width, _] = column_widths(&rows);
    for [port, pid, process, address] in std::iter::once(&HEADERS.map(str::to_owned)).chain(&rows) {
        writeln!(out, "{port:<port_width$}  {pid:<pid_width$}  {process:<process_width$}  {address}")?;
    }
    Ok(())
}

pub fn empty_message(port: Option<u16>) -> String {
    match port {
        Some(port) => format!("No visible process listens on TCP port {port}."),
        None => "No visible process listens on a TCP port.".to_owned(),
    }
}

/// The columns of one row, in the order of `HEADERS`.
pub fn cells(listener: &Listener) -> [String; HEADERS.len()] {
    [
        listener.port.to_string(),
        listener.owner.pid.to_string(),
        listener.owner.command.clone(),
        listener.address.clone(),
    ]
}

pub fn column_widths(rows: &[[String; HEADERS.len()]]) -> [usize; HEADERS.len()] {
    let mut widths = HEADERS.map(str::len);
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    widths
}
