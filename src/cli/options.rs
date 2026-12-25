use std::ops::RangeInclusive;
use std::time::Duration;

use super::{Format, Grouping};
use crate::error::Error;
use crate::kill::{Confirmation, Escalation};
use crate::listener::{Exposure, Protocol, Query};
use crate::ports::Ports;
use crate::table::{Column, Columns};

const DEFAULT_INTERVAL: Duration = Duration::from_secs(2);
const INTERVAL_SECONDS: RangeInclusive<u64> = 1..=3600;
const MAX_NAME_CHARS: usize = 100;

const OPTIONS_WITH_VALUE: &[&str] = &["--interval", "--process"];

/// Every option of every command. Which ones a command accepts is checked while reading them.
pub struct Options {
    pub protocol: Protocol,
    pub ports: Option<Ports>,
    pub columns: Columns,
    pub grouping: Grouping,
    pub format: Format,
    pub interval: Duration,
    pub confirmation: Confirmation,
    pub escalation: Escalation,
    process: Option<String>,
    exposure: Exposure,
}

impl Options {
    pub fn parse(args: &[String], accepted: &[&str]) -> Result<Self, Error> {
        let mut options = Options::new();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let (name, value) = split_option(arg);
            if !arg.starts_with('-') {
                options.set_ports(arg)?;
            } else if !accepted.contains(&name) {
                return Err(unknown_option(arg));
            } else if OPTIONS_WITH_VALUE.contains(&name) {
                let value = value.or_else(|| args.next().map(String::as_str));
                let value = value.ok_or_else(|| Error::Usage(format!("{name} needs a value")))?;
                options.set_value(name, value)?;
            } else if value.is_some() {
                return Err(Error::Usage(format!("{name} does not take a value")));
            } else {
                options.set_flag(name)?;
            }
        }
        Ok(options)
    }

    fn new() -> Self {
        Options {
            protocol: Protocol::Tcp,
            ports: None,
            columns: Columns::basic(),
            grouping: Grouping::ByListener,
            format: Format::Table,
            interval: DEFAULT_INTERVAL,
            confirmation: Confirmation::Ask,
            escalation: Escalation::Never,
            process: None,
            exposure: Exposure::Any,
        }
    }

    pub fn query(&self) -> Query {
        Query {
            protocol: self.protocol,
            ports: self.ports.clone(),
            process: self.process.clone(),
            exposure: self.exposure,
        }
    }

    pub fn has_notes(&self) -> bool {
        self.columns.contains(Column::Notes)
    }

    fn set_flag(&mut self, name: &str) -> Result<(), Error> {
        match name {
            "--udp" => self.protocol = Protocol::Udp,
            "--exposed" => self.exposure = Exposure::ExposedOnly,
            "--wide" => self.columns.add_wide(),
            "--notes" => self.columns.add_notes(),
            "--group" => self.grouping = Grouping::ByProcess,
            "--json" => self.format = Format::Json,
            "--yes" | "-y" => self.confirmation = Confirmation::AlreadyGiven,
            "--force" => self.escalation = Escalation::Sigkill,
            _ => return Err(unknown_option(name)),
        }
        Ok(())
    }

    fn set_value(&mut self, name: &str, value: &str) -> Result<(), Error> {
        match name {
            "--interval" => self.interval = parse_seconds(value, "an interval", INTERVAL_SECONDS)?,
            "--process" => self.process = Some(parse_name(value)?),
            _ => return Err(unknown_option(name)),
        }
        Ok(())
    }

    fn set_ports(&mut self, arg: &str) -> Result<(), Error> {
        if self.ports.is_some() {
            return Err(Error::Usage(format!("only one PORTS argument is accepted, {arg:?} is extra")));
        }
        self.ports = Some(Ports::parse(arg).map_err(Error::Usage)?);
        Ok(())
    }
}

fn unknown_option(arg: &str) -> Error {
    Error::Usage(format!("unknown option {arg:?}"))
}

/// Splits `--name=value`.
fn split_option(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (arg, None),
    }
}

fn parse_name(value: &str) -> Result<String, Error> {
    if value.is_empty() || value.chars().count() > MAX_NAME_CHARS {
        return Err(Error::Usage(format!("a process name needs 1 to {MAX_NAME_CHARS} characters")));
    }
    Ok(value.to_lowercase())
}

fn parse_seconds(value: &str, what: &str, accepted: RangeInclusive<u64>) -> Result<Duration, Error> {
    match value.parse() {
        Ok(seconds) if accepted.contains(&seconds) => Ok(Duration::from_secs(seconds)),
        _ => {
            let (first, last) = accepted.into_inner();
            Err(Error::Usage(format!("{value:?} is not {what} between {first} and {last} seconds")))
        }
    }
}
