use std::ffi::OsString;
use std::time::Duration;

use crate::error::Error;
use crate::kill::Confirmation;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Shows which process holds a TCP port and closes it on request.

Usage:
  marina-port [list] [PORT]                  List listening TCP ports
  marina-port watch [PORT] [--interval SEC]  Refresh the list on screen (default: 2 seconds)
  marina-port kill PORT [--yes]              Send SIGTERM to the process that holds PORT

Options:
  --interval SEC  Seconds between refreshes, from 1 to 3600
  -y, --yes       Do not ask before sending the signal
  -h, --help      Show this help
  -V, --version   Show the version

Keys in watch:
  Up, Down, Page Up, Page Down, Home, End  Move through the list
  q, Esc                                   Quit
";

const DEFAULT_INTERVAL: Duration = Duration::from_secs(2);
const INTERVAL_SECONDS: std::ops::RangeInclusive<u64> = 1..=3600;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    List { port: Option<u16> },
    Watch { port: Option<u16>, interval: Duration },
    Kill { port: u16, confirmation: Confirmation },
    Help,
    Version,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, Error> {
    let args = args.map(into_text).collect::<Result<Vec<_>, _>>()?;
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }
    let Some((command, rest)) = args.split_first() else {
        return Ok(Command::List { port: None });
    };
    match command.as_str() {
        "list" => parse_list(rest),
        "watch" => parse_watch(rest),
        "kill" => parse_kill(rest),
        "--version" | "-V" => Ok(Command::Version),
        port if port.starts_with(|c: char| c.is_ascii_digit()) => parse_list(&args),
        unknown => Err(Error::Usage(format!("unknown command {unknown:?}"))),
    }
}

fn into_text(arg: OsString) -> Result<String, Error> {
    arg.into_string().map_err(|arg| Error::Usage(format!("argument {arg:?} is not valid UTF-8")))
}

fn parse_list(args: &[String]) -> Result<Command, Error> {
    let mut port = None;
    for arg in args {
        set_port(&mut port, arg)?;
    }
    Ok(Command::List { port })
}

fn parse_watch(args: &[String]) -> Result<Command, Error> {
    let mut port = None;
    let mut interval = DEFAULT_INTERVAL;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--interval" => interval = parse_interval(args.next())?,
            _ => set_port(&mut port, arg)?,
        }
    }
    Ok(Command::Watch { port, interval })
}

fn parse_kill(args: &[String]) -> Result<Command, Error> {
    let mut port = None;
    let mut confirmation = Confirmation::Ask;
    for arg in args {
        match arg.as_str() {
            "--yes" | "-y" => confirmation = Confirmation::AlreadyGiven,
            _ => set_port(&mut port, arg)?,
        }
    }
    let port = port.ok_or_else(|| Error::Usage("kill needs a port".to_owned()))?;
    Ok(Command::Kill { port, confirmation })
}

fn set_port(port: &mut Option<u16>, arg: &str) -> Result<(), Error> {
    if arg.starts_with('-') {
        return Err(Error::Usage(format!("unknown option {arg:?}")));
    }
    if port.is_some() {
        return Err(Error::Usage(format!("only one port is accepted, {arg:?} is extra")));
    }
    *port = Some(parse_port(arg)?);
    Ok(())
}

fn parse_port(arg: &str) -> Result<u16, Error> {
    match arg.parse() {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(Error::Usage(format!("{arg:?} is not a port between 1 and 65535"))),
    }
}

fn parse_interval(arg: Option<&String>) -> Result<Duration, Error> {
    let arg = arg.ok_or_else(|| Error::Usage("--interval needs a number of seconds".to_owned()))?;
    match arg.parse() {
        Ok(seconds) if INTERVAL_SECONDS.contains(&seconds) => Ok(Duration::from_secs(seconds)),
        _ => Err(Error::Usage(format!("{arg:?} is not an interval between 1 and 3600 seconds"))),
    }
}
