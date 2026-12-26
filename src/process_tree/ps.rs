//! Asks `ps` about processes.

use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::Parents;
use super::facts::Facts;
use crate::error::Error;
use crate::os::Pid;
use crate::platform::PS;
use crate::process::{self, Limits};
use crate::text::printable;

#[cfg(test)]
mod tests;

/// `ucomm` is the bare name. `comm` is a path on macOS, and `command` and `args` would show the
/// arguments, which may contain secrets.
const COLUMNS: [&str; 5] = ["pid=", "ppid=", "etime=", "rss=", "ucomm="];

const LIMITS: Limits = Limits { timeout: Duration::from_secs(5), max_output_bytes: 4 * 1024 * 1024 };

pub fn parents() -> Result<Parents, Error> {
    let mut command = Command::new(PS);
    command.args(["-A", "-o", "pid=", "-o", "ppid="]);
    let output = process::run(&mut command, &LIMITS, &AtomicBool::new(false))?;
    if !output.status.success() {
        return Err(Error::UnknownAncestors);
    }
    parse_parents(&String::from_utf8_lossy(&output.stdout)).ok_or(Error::UnknownAncestors)
}

/// Reads lines of `PID PARENT_PID`. Any other line makes the whole result `None`.
fn parse_parents(output: &str) -> Option<Parents> {
    output.lines().map(parse_parent_line).collect()
}

fn parse_parent_line(line: &str) -> Option<(Pid, Pid)> {
    let mut numbers = line.split_whitespace().map(|number| number.parse().ok().map(Pid::from_raw));
    let pair = (numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(pair)
}

/// Describes every process, because the name of a parent is part of the answer, too.
pub fn all_facts(stop: &AtomicBool) -> Result<HashMap<Pid, Facts>, Error> {
    let mut command = Command::new(PS);
    command.arg("-A").args(COLUMNS.iter().flat_map(|column| ["-o", column]));
    let output = process::run(&mut command, &LIMITS, stop)?;
    if !output.status.success() {
        return Err(Error::PsFailed(output.status.to_string()));
    }
    // These facts are only shown, so an odd line is left out instead of hiding all the others.
    Ok(String::from_utf8_lossy(&output.stdout).lines().filter_map(parse_line).collect())
}

fn parse_line(line: &str) -> Option<(Pid, Facts)> {
    let (pid, rest) = next_word(line)?;
    let (parent, rest) = next_word(rest)?;
    let (elapsed, rest) = next_word(rest)?;
    let (memory, command) = next_word(rest)?;
    let facts = Facts {
        parent: Some(Pid::from_raw(parent.parse().ok()?)),
        uptime: Some(parse_elapsed(elapsed)?),
        memory_kib: memory.parse().ok()?,
        command: printable(command.trim()),
    };
    Some((Pid::from_raw(pid.parse().ok()?), facts))
}

fn next_word(text: &str) -> Option<(&str, &str)> {
    text.trim_start().split_once(char::is_whitespace)
}

/// Reads `[[days-]hours:]minutes:seconds`.
fn parse_elapsed(text: &str) -> Option<Duration> {
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (days.parse::<u32>().ok()?, clock),
        None => (0, text),
    };
    let parts = clock.split(':').map(|part| part.parse::<u32>().ok()).collect::<Option<Vec<_>>>()?;
    let (hours, minutes, seconds) = match parts[..] {
        [minutes, seconds] => (0, minutes, seconds),
        [hours, minutes, seconds] => (hours, minutes, seconds),
        _ => return None,
    };
    let hours = u64::from(days) * 24 + u64::from(hours);
    let minutes = hours * 60 + u64::from(minutes);
    Some(Duration::from_secs(minutes * 60 + u64::from(seconds)))
}
