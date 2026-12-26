//! Processes and their parents: which ones this program runs under, and facts to show.

use std::collections::HashMap;

use crate::error::Error;
use crate::os::{Pid, getpid};

pub mod facts;
#[cfg(unix)]
mod ps;
#[cfg(test)]
mod tests;
#[cfg(windows)]
pub mod windows;

#[cfg(windows)]
use self::windows as system;
#[cfg(unix)]
use ps as system;

type Parents = HashMap<Pid, Pid>;

/// Parent, grandparent and so on. Fails rather than returning an incomplete list.
pub fn own_ancestors() -> Result<Vec<Pid>, Error> {
    let parents = system::parents()?;
    if !parents.contains_key(&getpid()) {
        return Err(Error::UnknownAncestors);
    }
    Ok(ancestors(getpid(), &parents))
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
