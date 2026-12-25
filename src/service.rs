#[cfg(test)]
mod tests;

/// Ports that developers meet often. A name says what usually runs there, not what runs there now.
const KNOWN_PORTS: &[(u16, &str)] = &[
    (22, "ssh"),
    (25, "smtp"),
    (53, "dns"),
    (80, "http"),
    (443, "https"),
    (1025, "mailpit smtp"),
    (1433, "sql server"),
    (2375, "docker"),
    (3306, "mysql"),
    (4222, "nats"),
    (5353, "mdns"),
    (5432, "postgres"),
    (5672, "rabbitmq"),
    (6379, "redis"),
    (6443, "kubernetes"),
    (8025, "mailpit web"),
    (8443, "https"),
    (9092, "kafka"),
    (9200, "elasticsearch"),
    (11211, "memcached"),
    (11434, "ollama"),
    (15672, "rabbitmq web"),
    (27017, "mongodb"),
];

pub fn usual_service(port: u16) -> Option<&'static str> {
    let index = KNOWN_PORTS.binary_search_by_key(&port, |&(known, _)| known).ok()?;
    Some(KNOWN_PORTS[index].1)
}
