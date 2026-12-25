use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use nix::unistd::Pid;

use super::LIMITS;
use crate::error::Error;
use crate::platform::PS;
use crate::process;
use crate::text::printable;

#[cfg(test)]
mod tests;

/// `ucomm` is the bare name. `comm` is a path on macOS, and `command` and `args` would show the
/// arguments, which may contain secrets.
const COLUMNS: [&str; 5] = ["pid=", "ppid=", "etime=", "rss=", "ucomm="];

/// What `ps` knows about one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub parent: Pid,
    pub uptime: Duration,
    pub memory_kib: u64,
    pub command: String,
}

/// Describes every process, because the name of a parent is part of the answer, too.
pub fn all(stop: &AtomicBool) -> Result<HashMap<Pid, Facts>, Error> {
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
        parent: Pid::from_raw(parent.parse().ok()?),
        uptime: parse_elapsed(elapsed)?,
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
