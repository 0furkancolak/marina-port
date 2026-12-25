//! Shows each process once with all of its ports.

use std::io::{self, Write};

use crate::json::{self, Object, Value};
use crate::listener::{Listener, Owner, Query};
use crate::table::{self, Column, Columns, or_unknown};

#[cfg(test)]
mod tests;

struct Group<'a> {
    owner: &'a Owner,
    user: &'a Option<String>,
    directory: &'a Option<String>,
    ports: Vec<u16>,
}

/// Keeps the order of the listeners, so the process with the lowest port comes first.
fn group(listeners: &[Listener]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    for listener in listeners {
        match groups.iter_mut().find(|group| *group.owner == listener.owner) {
            // One port can appear several times in a row, once per address.
            Some(group) if group.ports.last() == Some(&listener.port) => {}
            Some(group) => group.ports.push(listener.port),
            None => groups.push(Group {
                owner: &listener.owner,
                user: &listener.user,
                directory: &listener.directory,
                ports: vec![listener.port],
            }),
        }
    }
    groups
}

pub fn print_table(
    out: &mut impl Write,
    listeners: &[Listener],
    query: &Query,
    columns: &Columns,
) -> io::Result<()> {
    if listeners.is_empty() {
        return writeln!(out, "{}", table::empty_message(query));
    }
    let is_wide = columns.contains(Column::User);
    let mut headers = vec!["PID", "PROCESS"];
    if is_wide {
        headers.extend(["USER", "DIRECTORY"]);
    }
    headers.push("PORTS");
    let rows = group(listeners).iter().map(|group| row(group, is_wide)).collect();
    table::print_rows(out, headers.into_iter().map(str::to_owned).collect(), rows)
}

fn row(group: &Group, is_wide: bool) -> Vec<String> {
    let mut row = vec![group.owner.pid.to_string(), group.owner.command.clone()];
    if is_wide {
        row.extend([or_unknown(group.user), or_unknown(group.directory)]);
    }
    let ports: Vec<_> = group.ports.iter().map(u16::to_string).collect();
    row.push(ports.join(", "));
    row
}

pub fn print_json(
    out: &mut impl Write,
    listeners: &[Listener],
    query: &Query,
    columns: &Columns,
) -> io::Result<()> {
    let is_wide = columns.contains(Column::User);
    let objects: Vec<_> = group(listeners).iter().map(|group| object(group, query, is_wide)).collect();
    json::print_array(out, &objects)
}

fn object(group: &Group, query: &Query, is_wide: bool) -> Object {
    let mut object = vec![
        ("pid", Value::Number(group.owner.pid.as_raw().unsigned_abs().into())),
        ("process", Value::text(&group.owner.command)),
        ("protocol", Value::protocol(query.protocol)),
        ("ports", Value::Numbers(group.ports.iter().copied().map(u64::from).collect())),
    ];
    if is_wide {
        object.push(("user", Value::text_or_null(group.user.as_deref())));
        object.push(("directory", Value::text_or_null(group.directory.as_deref())));
    }
    object
}
