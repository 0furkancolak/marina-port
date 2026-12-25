use std::time::Duration;

#[cfg(test)]
mod tests;

/// Process names are chosen by others, so they must not be able to send terminal control codes.
pub fn printable(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { char::REPLACEMENT_CHARACTER } else { c }).collect()
}

/// The two largest units, which is as exact as anyone reads it.
pub fn describe_duration(duration: Duration) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let seconds = duration.as_secs();
    match seconds {
        0..MINUTE => format!("{seconds} s"),
        MINUTE..HOUR => format!("{} min {} s", seconds / MINUTE, seconds % MINUTE),
        HOUR..DAY => format!("{} h {} min", seconds / HOUR, seconds % HOUR / MINUTE),
        DAY.. => format!("{} d {} h", seconds / DAY, seconds % DAY / HOUR),
    }
}

pub fn describe_memory(kib: u64) -> String {
    const KIB_PER_MIB: f64 = 1024.0;
    const MIB_PER_GIB: f64 = 1024.0;
    let mib = kib as f64 / KIB_PER_MIB;
    if mib < MIB_PER_GIB { format!("{mib:.1} MiB") } else { format!("{:.1} GiB", mib / MIB_PER_GIB) }
}
