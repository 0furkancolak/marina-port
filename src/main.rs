mod availability;
mod browser;
mod cli;
mod completions;
mod connections;
mod error;
mod groups;
mod info;
#[cfg(windows)]
mod ip_tables;
mod json;
mod kill;
mod listener;
#[cfg(unix)]
mod lsof;
mod os;
#[cfg(unix)]
mod platform;
mod ports;
#[cfg(unix)]
mod process;
mod process_tree;
mod service;
mod sockets;
mod table;
mod text;
mod watch;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use cli::{Command, Format, Grouping};
use error::Error;
use listener::Query;
use table::{Column, Columns};

/// The query named something specific and nothing was found, which a script can tell from a failure.
const EXIT_NOTHING_FOUND: u8 = 3;

fn main() -> ExitCode {
    match cli::parse(std::env::args_os().skip(1)).and_then(run) {
        Ok(code) => code,
        Err(error) => {
            // Nothing is left to report to if stderr itself is closed.
            let _ = writeln!(io::stderr(), "marina-port: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}

fn run(command: Command) -> Result<ExitCode, Error> {
    let mut stdout = io::stdout().lock();
    match command {
        Command::Help => ignore_closed_reader(stdout.write_all(cli::HELP.as_bytes()))?,
        Command::Completions { shell } => {
            ignore_closed_reader(stdout.write_all(shell.script().as_bytes()))?;
        }
        Command::Version => {
            ignore_closed_reader(writeln!(stdout, "marina-port {}", env!("CARGO_PKG_VERSION")))?;
        }
        Command::List { query, columns, grouping, format } => {
            return list(&query, &columns, grouping, format, &mut stdout);
        }
        Command::Watch { query, columns, interval } => {
            drop(stdout);
            watch::run(query, columns, interval)?;
        }
        Command::Connections { query, format } => return list_connections(&query, format, &mut stdout),
        Command::Info { query, format } => return show_info(&query, format, &mut stdout),
        Command::Free { first_port } => {
            writeln!(stdout, "{}", availability::find_free_port(first_port)?)?;
        }
        Command::Wait { endpoint, wanted, timeout } => {
            availability::wait_until(endpoint, wanted, timeout)?;
            ignore_closed_reader(writeln!(stdout, "{endpoint} is {}.", wanted.name()))?;
        }
        Command::Open { port } => {
            let url = browser::open(port)?;
            ignore_closed_reader(writeln!(stdout, "Opened {url}"))?;
        }
        Command::Kill { protocol, ports, confirmation, escalation } => {
            kill::run(protocol, &ports, confirmation, escalation, &mut io::stdin().lock(), &mut stdout)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn list(
    query: &Query,
    columns: &Columns,
    grouping: Grouping,
    format: Format,
    out: &mut impl Write,
) -> Result<ExitCode, Error> {
    let mut listeners = sockets::scan(query)?;
    if columns.contains(Column::Directory) {
        sockets::add_directories(&mut listeners, &AtomicBool::new(false))?;
    }
    ignore_closed_reader(match (grouping, format) {
        (Grouping::ByListener, Format::Table) => table::print(out, &listeners, query, columns),
        (Grouping::ByListener, Format::Json) => json::print(out, &listeners, query.protocol, columns),
        (Grouping::ByProcess, Format::Table) => groups::print_table(out, &listeners, query, columns),
        (Grouping::ByProcess, Format::Json) => groups::print_json(out, &listeners, query, columns),
    })?;
    Ok(exit_code(query, listeners.len()))
}

fn list_connections(query: &Query, format: Format, out: &mut impl Write) -> Result<ExitCode, Error> {
    let connections = sockets::scan_connections(query)?;
    ignore_closed_reader(match format {
        Format::Table => connections::print_table(out, &connections, query.protocol),
        Format::Json => connections::print_json(out, &connections, query.protocol),
    })?;
    Ok(exit_code(query, connections.len()))
}

fn show_info(query: &Query, format: Format, out: &mut impl Write) -> Result<ExitCode, Error> {
    let details = info::look_up(sockets::scan(query)?, query.protocol, &AtomicBool::new(false))?;
    ignore_closed_reader(match format {
        Format::Table if details.is_empty() => writeln!(out, "{}", table::empty_message(query)),
        Format::Table => info::print_text(out, &details),
        Format::Json => info::print_json(out, &details),
    })?;
    Ok(exit_code(query, details.len()))
}

fn exit_code(query: &Query, found: usize) -> ExitCode {
    if found == 0 && query.is_specific() { ExitCode::from(EXIT_NOTHING_FOUND) } else { ExitCode::SUCCESS }
}

/// Commands that only print have done their job once the reader has seen enough, as in
/// `marina-port | head -1`. `kill` must not use this, because it may not have sent its signal yet.
fn ignore_closed_reader(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}
