use std::ops::RangeInclusive;
use std::{fmt, iter};

use crate::listener::Protocol;

#[cfg(test)]
mod tests;

const MAX_ITEMS: usize = 100;

/// The ports a command is about, such as `80`, `80,443` or `3000-3010`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ports(Vec<RangeInclusive<u16>>);

impl Ports {
    pub fn single(port: u16) -> Self {
        Ports(iter::once(port..=port).collect())
    }

    /// The error is a sentence for the user.
    pub fn parse(text: &str) -> Result<Self, String> {
        let ranges = text.split(',').map(parse_item).collect::<Result<Vec<_>, _>>()?;
        if ranges.len() > MAX_ITEMS {
            return Err(format!("more than {MAX_ITEMS} ports or ranges in one list"));
        }
        Ok(Ports(ranges))
    }

    pub fn contains(&self, port: u16) -> bool {
        self.0.iter().any(|range| range.contains(&port))
    }

    /// For the end of a sentence, as in "listens on TCP port 80".
    pub fn describe(&self, protocol: Protocol) -> String {
        let noun = if self.as_single().is_some() { "port" } else { "ports" };
        format!("{protocol} {noun} {self}")
    }

    /// The port, when there is exactly one.
    pub fn as_single(&self) -> Option<u16> {
        match self.0.as_slice() {
            [range] if range.start() == range.end() => Some(*range.start()),
            _ => None,
        }
    }
}

fn parse_item(item: &str) -> Result<RangeInclusive<u16>, String> {
    let Some((first, last)) = item.split_once('-') else {
        let port = parse_port(item)?;
        return Ok(port..=port);
    };
    let (first, last) = (parse_port(first)?, parse_port(last)?);
    if first > last {
        return Err(format!("the range {item:?} ends before it starts"));
    }
    Ok(first..=last)
}

fn parse_port(text: &str) -> Result<u16, String> {
    match text.parse() {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(format!("{text:?} is not a port between 1 and 65535")),
    }
}

impl fmt::Display for Ports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, range) in self.0.iter().enumerate() {
            let separator = if index == 0 { "" } else { "," };
            write!(f, "{separator}{}", range.start())?;
            if range.start() != range.end() {
                write!(f, "-{}", range.end())?;
            }
        }
        Ok(())
    }
}
