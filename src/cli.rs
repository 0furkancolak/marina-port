use std::ffi::OsString;
use std::time::Duration;

use crate::availability::PortState;
use crate::completions::Shell;
use crate::error::Error;
use crate::kill::{Confirmation, Escalation};
use crate::listener::{Endpoint, Protocol, Query};
use crate::ports::Ports;
use crate::table::Columns;
use options::Options;

mod options;
#[cfg(test)]
mod tests;

pub const HELP: &str = include_str!("cli/help.txt");

const LIST_OPTIONS: &[&str] = &["--udp", "--process", "--exposed", "--wide", "--notes", "--group", "--json"];
const WATCH_OPTIONS: &[&str] = &["--udp", "--process", "--exposed", "--wide", "--notes", "--interval"];
const KILL_OPTIONS: &[&str] = &["--udp", "--force", "--yes", "-y"];
const CONNECTIONS_OPTIONS: &[&str] = &["--udp", "--process", "--json"];
const INFO_OPTIONS: &[&str] = &["--udp", "--json"];
const FREE_OPTIONS: &[&str] = &["--from"];
const WAIT_OPTIONS: &[&str] = &["--udp", "--until", "--timeout"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Json,
}

/// What one row of the list stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    ByListener,
    ByProcess,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    List { query: Query, columns: Columns, grouping: Grouping, format: Format },
    Watch { query: Query, columns: Columns, interval: Duration },
    Kill { protocol: Protocol, ports: Ports, confirmation: Confirmation, escalation: Escalation },
    Connections { query: Query, format: Format },
    Info { query: Query, format: Format },
    Free { first_port: u16 },
    Wait { endpoint: Endpoint, wanted: PortState, timeout: Duration },
    Open { port: u16 },
    Completions { shell: Shell },
    Help,
    Version,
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
        "connections" => parse_connections(rest),
        "info" => parse_info(rest),
        "free" => parse_free(rest),
        "wait" => parse_wait(rest),
        "open" => parse_open(rest),
        "completions" => parse_completions(rest),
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
    let options = Options::parse(args, LIST_OPTIONS)?;
    if options.grouping == Grouping::ByProcess && options.has_notes() {
        return Err(Error::Usage("--notes describes one port and cannot be used with --group".to_owned()));
    }
    let query = options.query();
    Ok(Command::List { query, columns: options.columns, grouping: options.grouping, format: options.format })
}

fn parse_watch(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, WATCH_OPTIONS)?;
    Ok(Command::Watch { query: options.query(), columns: options.columns, interval: options.interval })
}

fn parse_kill(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, KILL_OPTIONS)?;
    let ports = options.ports.ok_or_else(|| Error::Usage("kill needs a port".to_owned()))?;
    let (confirmation, escalation) = (options.confirmation, options.escalation);
    Ok(Command::Kill { protocol: options.protocol, ports, confirmation, escalation })
}

fn parse_connections(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, CONNECTIONS_OPTIONS)?;
    Ok(Command::Connections { query: options.query(), format: options.format })
}

fn parse_info(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, INFO_OPTIONS)?;
    if options.ports.is_none() {
        return Err(Error::Usage("info needs a port".to_owned()));
    }
    Ok(Command::Info { query: options.query(), format: options.format })
}

fn parse_free(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, FREE_OPTIONS)?;
    if options.ports.is_some() {
        return Err(Error::Usage("free takes its first port from --from".to_owned()));
    }
    Ok(Command::Free { first_port: options.first_port })
}

fn parse_wait(args: &[String]) -> Result<Command, Error> {
    let options = Options::parse(args, WAIT_OPTIONS)?;
    let endpoint = Endpoint { protocol: options.protocol, port: options.single_port("wait")? };
    Ok(Command::Wait { endpoint, wanted: options.wanted_state, timeout: options.timeout })
}

fn parse_open(args: &[String]) -> Result<Command, Error> {
    Ok(Command::Open { port: Options::parse(args, &[])?.single_port("open")? })
}

fn parse_completions(args: &[String]) -> Result<Command, Error> {
    let shell = match args {
        [name] => Shell::from_name(name),
        _ => None,
    };
    let shell = shell.ok_or_else(|| Error::Usage("completions needs bash, zsh or fish".to_owned()))?;
    Ok(Command::Completions { shell })
}
