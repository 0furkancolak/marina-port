use super::*;

#[test]
fn durations_use_two_units() {
    for (seconds, expected) in [
        (0, "0 s"),
        (59, "59 s"),
        (60, "1 min 0 s"),
        (3599, "59 min 59 s"),
        (3600, "1 h 0 min"),
        (86_399, "23 h 59 min"),
        (90_000, "1 d 1 h"),
    ] {
        assert_eq!(describe_duration(Duration::from_secs(seconds)), expected);
    }
}

#[test]
fn memory_uses_a_readable_unit() {
    assert_eq!(describe_memory(512), "0.5 MiB");
    assert_eq!(describe_memory(44_552), "43.5 MiB");
    assert_eq!(describe_memory(3 * 1024 * 1024), "3.0 GiB");
}

#[test]
fn control_characters_are_replaced() {
    assert_eq!(printable("a\u{1b}[2Jç\n"), "a\u{fffd}[2Jç\u{fffd}");
}
