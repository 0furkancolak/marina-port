mod cli;
mod error;
mod json;
mod kill;
mod listener;
mod lsof;
mod platform;
mod process;
mod process_tree;
mod table;
mod watch;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use cli::{Command, Format};
use error::Error;
use listener::Query;
use table::Columns;

/// `list PORT` found no process, which a script can tell from a failure.
const EXIT_PORT_FREE: u8 = 3;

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
        Command::Version => {
            ignore_closed_reader(writeln!(stdout, "marina-port {}", env!("CARGO_PKG_VERSION")))?;
        }
        Command::List { query, columns, format } => return list(query, columns, format, &mut stdout),
        Command::Watch { query, columns, interval } => {
            drop(stdout);
            watch::run(query, columns, interval)?;
        }
        Command::Kill { endpoint, confirmation, escalation } => {
            kill::run(endpoint, confirmation, escalation, &mut io::stdin().lock(), &mut stdout)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn list(query: Query, columns: Columns, format: Format, out: &mut impl Write) -> Result<ExitCode, Error> {
    let mut listeners = lsof::scan(query)?;
    if columns == Columns::Wide {
        lsof::add_directories(&mut listeners, &AtomicBool::new(false))?;
    }
    ignore_closed_reader(match format {
        Format::Table => table::print(out, &listeners, query, columns),
        Format::Json => json::print(out, &listeners, query.protocol, columns),
    })?;
    let port_is_free = query.port.is_some() && listeners.is_empty();
    Ok(if port_is_free { ExitCode::from(EXIT_PORT_FREE) } else { ExitCode::SUCCESS })
}

/// Commands that only print have done their job once the reader has seen enough, as in
/// `marina-port | head -1`. `kill` must not use this, because it may not have sent its signal yet.
fn ignore_closed_reader(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}
