//! What `ps` tells about processes: which ones this program runs under, and facts to show.

use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use nix::unistd::{Pid, getpid};

use crate::error::Error;
use crate::platform::PS;
use crate::process::{self, Limits};

pub mod facts;
#[cfg(test)]
mod tests;

const LIMITS: Limits = Limits { timeout: Duration::from_secs(5), max_output_bytes: 4 * 1024 * 1024 };

type Parents = HashMap<Pid, Pid>;

/// Parent, grandparent and so on. Fails rather than returning an incomplete list.
pub fn own_ancestors() -> Result<Vec<Pid>, Error> {
    let mut command = Command::new(PS);
    command.args(["-A", "-o", "pid=", "-o", "ppid="]);
    let output = process::run(&mut command, &LIMITS, &AtomicBool::new(false))?;
    if !output.status.success() {
        return Err(Error::UnknownAncestors);
    }
    let parents = parse(&String::from_utf8_lossy(&output.stdout)).ok_or(Error::UnknownAncestors)?;
    if !parents.contains_key(&getpid()) {
        return Err(Error::UnknownAncestors);
    }
    Ok(ancestors(getpid(), &parents))
}

/// Reads lines of `PID PARENT_PID`. Any other line makes the whole result `None`.
fn parse(output: &str) -> Option<Parents> {
    output.lines().map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<(Pid, Pid)> {
    let mut numbers = line.split_whitespace().map(|number| number.parse().ok().map(Pid::from_raw));
    let pair = (numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(pair)
}

fn ancestors(pid: Pid, parents: &Parents) -> Vec<Pid> {
    let mut chain = Vec::new();
    let mut current = pid;
    while let Some(&parent) = parents.get(&current) {
        // The processes were not all read at the same instant, so a reused PID could form a circle.
        if parent == pid || chain.contains(&parent) {
            break;
        }
        chain.push(parent);
        current = parent;
    }
    chain
}
