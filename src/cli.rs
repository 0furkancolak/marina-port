use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::error::Error;
use crate::kill::Confirmation;
use crate::listener::{Protocol, Query};
use crate::table::Columns;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Shows which process holds a TCP or UDP port and closes it on request.

Usage:
  marina-port [list] [PORT] [--udp] [--wide] [--json]
      List listening ports, or only the process that holds PORT
  marina-port watch [PORT] [--udp] [--wide] [--interval SEC]
      Refresh the list on screen (default: every 2 seconds)
  marina-port kill PORT [--udp] [--yes]
      Send SIGTERM to the process that holds PORT

Options:
  --udp           Look at UDP ports instead of TCP ports
  --wide          Add the user and the working directory of the process
  --json          Print one JSON array
  --interval SEC  Seconds between refreshes, from 1 to 3600
  -y, --yes       Do not ask before sending the signal
  -h, --help      Show this help
  -V, --version   Show the version

Keys in watch:
  Up, Down, Page Up, Page Down, Home, End  Move through the list
  q, Esc                                   Quit

Exit codes:
  0  Done
  1  Failed or not confirmed
  2  Wrong arguments
  3  'list PORT' found no process on that port
";

const DEFAULT_INTERVAL: Duration = Duration::from_secs(2);
const INTERVAL_SECONDS: RangeInclusive<u64> = 1..=3600;

const LIST_OPTIONS: &[&str] = &["--udp", "--wide", "--json"];
const WATCH_OPTIONS: &[&str] = &["--udp", "--wide", "--interval"];
const KILL_OPTIONS: &[&str] = &["--udp", "--yes", "-y"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Json,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    List { query: Query, columns: Columns, format: Format },
    Watch { query: Query, columns: Columns, interval: Duration },
    Kill { protocol: Protocol, port: u16, confirmation: Confirmation },
    Help,
    Version,
}

/// Every option of every command. Which ones a command accepts is checked while reading them.
struct Options {
    protocol: Protocol,
    port: Option<u16>,
    columns: Columns,
    format: Format,
    interval: Duration,
    confirmation: Confirmation,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, Error> {
    let args = args.map(into_text).collect::<Result<Vec<_>, _>>()?;
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }
    let Some((command, rest)) = args.split_first() else {
        return parse_list(&args);
    };
    match command.as_str() {
        "list" => parse_list(rest),
        "watch" => parse_watch(rest),
        "kill" => parse_kill(rest),
        "--version" | "-V" => Ok(Command::Version),
        first if is_port_or_option(first) => parse_list(&args),
        unknown => Err(Error::Usage(format!("unknown command {unknown:?}"))),
    }
}

fn into_text(arg: OsString) -> Result<String, Error> {
    arg.into_string().map_err(|arg| Error::Usage(format!("argument {arg:?} is not valid UTF-8")))
}

fn is_port_or_option(arg: &str) -> bool {
    arg.starts_with(|c: char| c == '-' || c.is_ascii_digit())
}

fn parse_list(args: &[String]) -> Result<Command, Error> {
    let options = parse_options(args, LIST_OPTIONS)?;
    Ok(Command::List { query: options.query(), columns: options.columns, format: options.format })
}

fn parse_watch(args: &[String]) -> Result<Command, Error> {
    let options = parse_options(args, WATCH_OPTIONS)?;
    Ok(Command::Watch { query: options.query(), columns: options.columns, interval: options.interval })
}

fn parse_kill(args: &[String]) -> Result<Command, Error> {
    let options = parse_options(args, KILL_OPTIONS)?;
    let port = options.port.ok_or_else(|| Error::Usage("kill needs a port".to_owned()))?;
    Ok(Command::Kill { protocol: options.protocol, port, confirmation: options.confirmation })
}

impl Options {
    fn new() -> Self {
        Options {
            protocol: Protocol::Tcp,
            port: None,
            columns: Columns::Basic,
            format: Format::Table,
            interval: DEFAULT_INTERVAL,
            confirmation: Confirmation::Ask,
        }
    }

    fn query(&self) -> Query {
        Query { protocol: self.protocol, port: self.port }
    }

    fn set_port(&mut self, arg: &str) -> Result<(), Error> {
        if self.port.is_some() {
            return Err(Error::Usage(format!("only one port is accepted, {arg:?} is extra")));
        }
        self.port = Some(parse_port(arg)?);
        Ok(())
    }
}

fn parse_options(args: &[String], accepted: &[&str]) -> Result<Options, Error> {
    let mut options = Options::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if !arg.starts_with('-') {
            options.set_port(arg)?;
            continue;
        }
        let (name, value) = split_option(arg);
        if !accepted.contains(&name) {
            return Err(Error::Usage(format!("unknown option {arg:?}")));
        }
        if name == "--interval" {
            options.interval = parse_interval(value.or_else(|| args.next().map(String::as_str)))?;
            continue;
        }
        if value.is_some() {
            return Err(Error::Usage(format!("{name} does not take a value")));
        }
        match name {
            "--udp" => options.protocol = Protocol::Udp,
            "--wide" => options.columns = Columns::Wide,
            "--json" => options.format = Format::Json,
            "--yes" | "-y" => options.confirmation = Confirmation::AlreadyGiven,
            _ => return Err(Error::Usage(format!("unknown option {arg:?}"))),
        }
    }
    Ok(options)
}

/// Splits `--name=value`.
fn split_option(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (arg, None),
    }
}

fn parse_port(arg: &str) -> Result<u16, Error> {
    match arg.parse() {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(Error::Usage(format!("{arg:?} is not a port between 1 and 65535"))),
    }
}

fn parse_interval(arg: Option<&str>) -> Result<Duration, Error> {
    let arg = arg.ok_or_else(|| Error::Usage("--interval needs a number of seconds".to_owned()))?;
    match arg.parse() {
        Ok(seconds) if INTERVAL_SECONDS.contains(&seconds) => Ok(Duration::from_secs(seconds)),
        _ => Err(Error::Usage(format!("{arg:?} is not an interval between 1 and 3600 seconds"))),
    }
}
