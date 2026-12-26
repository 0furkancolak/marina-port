//! Everything that is known about a listener and the process behind it.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::error::Error;
use crate::json::{self, Object, Value};
use crate::listener::{Listener, Owner, Protocol};
use crate::os::Pid;
use crate::process_tree::facts::{self, Facts};
use crate::service::usual_service;
use crate::sockets;
use crate::table::or_unknown;
use crate::text::{describe_duration, describe_memory};

#[cfg(test)]
mod tests;

const LABEL_WIDTH: usize = 13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub protocol: Protocol,
    pub listener: Listener,
    pub uptime: Option<Duration>,
    pub memory_kib: Option<u64>,
    pub parent: Option<Owner>,
}

pub fn look_up(
    mut listeners: Vec<Listener>,
    protocol: Protocol,
    stop: &AtomicBool,
) -> Result<Vec<Details>, Error> {
    sockets::add_directories(&mut listeners, stop)?;
    let facts = facts::all(stop)?;
    Ok(listeners.into_iter().map(|listener| describe(listener, protocol, &facts)).collect())
}

pub fn look_up_one(listener: Listener, protocol: Protocol, stop: &AtomicBool) -> Result<Details, Error> {
    let mut listeners = [listener];
    sockets::add_directories(&mut listeners, stop)?;
    let [listener] = listeners;
    Ok(describe(listener, protocol, &facts::all(stop)?))
}

/// A process that ended in the meantime has no facts any more.
fn describe(listener: Listener, protocol: Protocol, facts: &HashMap<Pid, Facts>) -> Details {
    let own = facts.get(&listener.owner.pid).filter(|_| !listener.owner.has_ended());
    let parent = own.and_then(|own| {
        let pid = own.parent?;
        Some(Owner { pid, command: facts.get(&pid)?.command.clone() })
    });
    Details {
        protocol,
        uptime: own.and_then(|own| own.uptime),
        memory_kib: own.map(|own| own.memory_kib),
        parent,
        listener,
    }
}

impl Details {
    /// Labels and values, in the order in which they are shown.
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let listener = &self.listener;
        let usual = usual_service(listener.port).map(|service| format!(" (usually {service})"));
        let exposed = if listener.is_exposed() { " (exposed to the network)" } else { "" };
        vec![
            ("Port", format!("{} {}{}", self.protocol, listener.port, usual.unwrap_or_default())),
            ("Address", format!("{}{exposed}", listener.address)),
            ("Process", listener.owner.to_string()),
            ("User", or_unknown(&listener.user)),
            ("Directory", or_unknown(&listener.directory)),
            ("Running for", or_unknown(&self.uptime.map(describe_duration))),
            ("Memory", or_unknown(&self.memory_kib.map(describe_memory))),
            ("Parent", or_unknown(&self.parent.as_ref().map(Owner::to_string))),
        ]
    }

    fn object(&self) -> Object {
        let listener = &self.listener;
        vec![
            ("port", Value::Number(listener.port.into())),
            ("protocol", Value::protocol(self.protocol)),
            ("pid", Value::pid(listener.owner.pid)),
            ("process", Value::text(&listener.owner.command)),
            ("address", Value::text(&listener.address)),
            ("user", Value::text_or_null(listener.user.as_deref())),
            ("directory", Value::text_or_null(listener.directory.as_deref())),
            ("service", Value::text_or_null(usual_service(listener.port))),
            ("exposed", Value::Bool(listener.is_exposed())),
            ("uptime_seconds", self.uptime.map_or(Value::Null, |uptime| Value::Number(uptime.as_secs()))),
            ("memory_kib", self.memory_kib.map_or(Value::Null, Value::Number)),
            ("parent_pid", self.parent.as_ref().map_or(Value::Null, |parent| Value::pid(parent.pid))),
            ("parent", Value::text_or_null(self.parent.as_ref().map(|parent| parent.command.as_str()))),
        ]
    }
}

pub fn print_text(out: &mut impl Write, details: &[Details]) -> io::Result<()> {
    for (index, details) in details.iter().enumerate() {
        if index > 0 {
            writeln!(out)?;
        }
        for (label, value) in details.lines() {
            writeln!(out, "{label:<LABEL_WIDTH$}{value}")?;
        }
    }
    Ok(())
}

pub fn print_json(out: &mut impl Write, details: &[Details]) -> io::Result<()> {
    let objects: Vec<_> = details.iter().map(Details::object).collect();
    json::print_array(out, &objects)
}
