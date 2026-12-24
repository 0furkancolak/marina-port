mod cli;
mod error;
mod kill;
mod listener;
mod lsof;
mod platform;
mod process;
mod table;
mod watch;

use std::io::{self, Write};
use std::process::ExitCode;

use cli::Command;
use error::Error;

fn main() -> ExitCode {
    match cli::parse(std::env::args_os().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.is_broken_pipe() => ExitCode::SUCCESS,
        Err(error) => {
            // Nothing is left to report to if stderr itself is closed.
            let _ = writeln!(io::stderr(), "marina-port: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}

fn run(command: Command) -> Result<(), Error> {
    let mut stdout = io::stdout().lock();
    match command {
        Command::Help => stdout.write_all(cli::HELP.as_bytes())?,
        Command::Version => writeln!(stdout, "marina-port {}", env!("CARGO_PKG_VERSION"))?,
        Command::List { port } => table::print(&mut stdout, &lsof::scan(port)?, port)?,
        Command::Watch { port, interval } => {
            drop(stdout);
            watch::run(port, interval)?;
        }
        Command::Kill { port, confirmation } => {
            kill::run(port, confirmation, &mut io::stdin().lock(), &mut stdout)?;
        }
    }
    Ok(())
}
