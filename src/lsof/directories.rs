//! Parses working directories from the output of `lsof -d cwd -Fpftn`.

use std::collections::HashMap;

use nix::unistd::Pid;

use super::fields::{parse_pid, split_line, unescape, unexpected};
use crate::error::Error;
use crate::text::printable;

#[cfg(test)]
mod tests;

/// `lsof` reports another type, and an error text in place of the name, when it may not look.
const DIRECTORY_TYPE: &str = "DIR";

pub fn parse(output: &str) -> Result<HashMap<Pid, String>, Error> {
    let mut directories = HashMap::new();
    let mut pid = None;
    let mut is_directory = false;
    for (field, value) in output.lines().filter_map(split_line) {
        match field {
            'p' => pid = Some(parse_pid(value)?),
            'f' => is_directory = false,
            't' => is_directory = value == DIRECTORY_TYPE,
            'n' if is_directory => {
                let pid = pid.ok_or_else(|| unexpected("directory without a PID", value))?;
                directories.insert(pid, printable(&unescape(value)));
            }
            _ => {}
        }
    }
    Ok(directories)
}
