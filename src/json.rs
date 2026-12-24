use std::io::{self, Write};

use crate::listener::{Listener, Protocol};
use crate::table::Columns;

#[cfg(test)]
mod tests;

/// Prints one array with one object per listener. The wide columns appear only when asked for, and
/// are `null` when unknown.
pub fn print(
    out: &mut impl Write,
    listeners: &[Listener],
    protocol: Protocol,
    columns: Columns,
) -> io::Result<()> {
    let objects: Vec<_> = listeners.iter().map(|listener| object(listener, protocol, columns)).collect();
    writeln!(out, "[{}]", objects.join(","))
}

fn object(listener: &Listener, protocol: Protocol, columns: Columns) -> String {
    let mut members = vec![
        format!(r#""port":{}"#, listener.port),
        format!(r#""protocol":{}"#, quote(&protocol.to_string().to_lowercase())),
        format!(r#""pid":{}"#, listener.owner.pid),
        format!(r#""process":{}"#, quote(&listener.owner.command)),
        format!(r#""address":{}"#, quote(&listener.address)),
    ];
    if columns == Columns::Wide {
        members.push(format!(r#""user":{}"#, quote_or_null(&listener.user)));
        members.push(format!(r#""directory":{}"#, quote_or_null(&listener.directory)));
    }
    format!("{{{}}}", members.join(","))
}

fn quote_or_null(text: &Option<String>) -> String {
    text.as_deref().map_or("null".to_owned(), quote)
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
