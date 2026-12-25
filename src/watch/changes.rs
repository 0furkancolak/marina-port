use std::time::{Duration, Instant};

use crate::listener::Listener;

#[cfg(test)]
mod tests;

/// How long a change stays marked.
const MARK_TIME: Duration = Duration::from_secs(5);
const MAX_NAMED_PORTS: usize = 3;

/// The listeners that appeared or disappeared a moment ago.
#[derive(Default)]
pub struct Changes {
    opened: Vec<(Listener, Instant)>,
    closed: Vec<(Listener, Instant)>,
}

impl Changes {
    pub fn record(&mut self, before: &[Listener], after: &[Listener], now: Instant) {
        self.opened.extend(missing_from(before, after).map(|listener| (listener.clone(), now)));
        self.closed.extend(missing_from(after, before).map(|listener| (listener.clone(), now)));
        self.opened.retain(|(listener, at)| is_recent(*at, now) && contains(after, listener));
        self.closed.retain(|(listener, at)| is_recent(*at, now) && !contains(after, listener));
    }

    pub fn is_new(&self, listener: &Listener, now: Instant) -> bool {
        self.opened.iter().any(|(opened, at)| is_recent(*at, now) && opened.is_same_socket(listener))
    }

    /// Names the ports that were closed, as in `closed: 3000 node`.
    pub fn describe_closed(&self, now: Instant) -> Option<String> {
        let mut names: Vec<String> = Vec::new();
        for (listener, _) in self.closed.iter().filter(|(_, at)| is_recent(*at, now)) {
            let name = format!("{} {}", listener.port, listener.owner.command);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let unnamed = names.len().saturating_sub(MAX_NAMED_PORTS);
        names.truncate(MAX_NAMED_PORTS);
        match (names.is_empty(), unnamed) {
            (true, _) => None,
            (false, 0) => Some(format!("closed: {}", names.join(", "))),
            (false, _) => Some(format!("closed: {} and {unnamed} more", names.join(", "))),
        }
    }
}

fn missing_from<'a>(known: &[Listener], listeners: &'a [Listener]) -> impl Iterator<Item = &'a Listener> {
    listeners.iter().filter(|listener| !contains(known, listener))
}

fn contains(listeners: &[Listener], wanted: &Listener) -> bool {
    listeners.iter().any(|listener| listener.is_same_socket(wanted))
}

fn is_recent(at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(at) < MARK_TIME
}
