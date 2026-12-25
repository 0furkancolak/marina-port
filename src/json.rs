use std::io::{self, Write};

use nix::unistd::Pid;

use crate::listener::{Listener, Protocol};
use crate::service::usual_service;
use crate::table::{Column, Columns};

#[cfg(test)]
mod tests;

pub enum Value {
    Number(u64),
    Text(String),
    Bool(bool),
    Numbers(Vec<u64>),
    Null,
}

impl Value {
    pub fn text(text: impl Into<String>) -> Self {
        Value::Text(text.into())
    }

    pub fn text_or_null(text: Option<impl Into<String>>) -> Self {
        text.map_or(Value::Null, Value::text)
    }

    pub fn protocol(protocol: Protocol) -> Self {
        Value::Text(protocol.to_string().to_lowercase())
    }

    pub fn pid(pid: Pid) -> Self {
        Value::Number(pid.as_raw().unsigned_abs().into())
    }
}

/// The members of one object, in the order in which they are printed.
pub type Object = Vec<(&'static str, Value)>;

pub fn print_array(out: &mut impl Write, objects: &[Object]) -> io::Result<()> {
    let objects: Vec<_> = objects.iter().map(render_object).collect();
    writeln!(out, "[{}]", objects.join(","))
}

/// Prints one object per listener. The optional columns appear only when asked for, and are `null`
/// when unknown.
pub fn print(
    out: &mut impl Write,
    listeners: &[Listener],
    protocol: Protocol,
    columns: &Columns,
) -> io::Result<()> {
    let objects: Vec<_> = listeners.iter().map(|listener| describe(listener, protocol, columns)).collect();
    print_array(out, &objects)
}

fn describe(listener: &Listener, protocol: Protocol, columns: &Columns) -> Object {
    let mut object = vec![
        ("port", Value::Number(listener.port.into())),
        ("protocol", Value::protocol(protocol)),
        ("pid", Value::pid(listener.owner.pid)),
        ("process", Value::text(&listener.owner.command)),
        ("address", Value::text(&listener.address)),
    ];
    if columns.contains(Column::User) {
        object.push(("user", Value::text_or_null(listener.user.as_deref())));
    }
    if columns.contains(Column::Directory) {
        object.push(("directory", Value::text_or_null(listener.directory.as_deref())));
    }
    if columns.contains(Column::Notes) {
        object.push(("service", Value::text_or_null(usual_service(listener.port))));
        object.push(("exposed", Value::Bool(listener.is_exposed())));
    }
    object
}

fn render_object(object: &Object) -> String {
    let members: Vec<_> =
        object.iter().map(|(name, value)| format!("{}:{}", quote(name), render(value))).collect();
    format!("{{{}}}", members.join(","))
}

fn render(value: &Value) -> String {
    match value {
        Value::Number(number) => number.to_string(),
        Value::Text(text) => quote(text),
        Value::Bool(value) => value.to_string(),
        Value::Numbers(numbers) => {
            let numbers: Vec<_> = numbers.iter().map(u64::to_string).collect();
            format!("[{}]", numbers.join(","))
        }
        Value::Null => "null".to_owned(),
    }
}

fn quote(text: &str) -> String {
    let mut quoted = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            c if c.is_ascii_control() => quoted.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}
