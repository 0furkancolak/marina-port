use super::*;

#[test]
fn parents_are_read() {
    let parents = parse_parents("    1     0\n  20     1\n").unwrap();
    let pid = Pid::from_raw;
    assert_eq!(parents, Parents::from([(pid(1), pid(0)), (pid(20), pid(1))]));
}

#[test]
fn malformed_output_is_not_trusted() {
    for output in ["1\n", "1 x\n", "1 0\nPID PPID\n", "1 0 5\n", "1 0\n\n"] {
        assert!(parse_parents(output).is_none(), "{output:?}");
    }
}

#[test]
fn line_with_spaces_in_the_name() {
    let (pid, facts) = parse_line("  412     1 02-03:04:05  44552 Google Chrome He").unwrap();
    assert_eq!(pid, Pid::from_raw(412));
    assert_eq!(facts.parent, Some(Pid::from_raw(1)));
    assert_eq!(facts.uptime, Some(Duration::from_secs(((2 * 24 + 3) * 60 + 4) * 60 + 5)));
    assert_eq!(facts.memory_kib, 44552);
    assert_eq!(facts.command, "Google Chrome He");
}

#[test]
fn elapsed_times_of_every_length() {
    for (text, seconds) in [("00:07", 7), ("05:57", 357), ("01:00:00", 3600), ("1-00:00:00", 86_400)] {
        assert_eq!(parse_elapsed(text), Some(Duration::from_secs(seconds)), "{text}");
    }
    for text in ["", "7", "a:b", "1:2:3:4", "-1:00", "1-", "99999999999:00"] {
        assert_eq!(parse_elapsed(text), None, "{text:?}");
    }
}

#[test]
fn odd_lines_are_left_out() {
    for line in ["", "1", "1 0 00:01", "x 0 00:01 5 init", "1 0 - 5 init"] {
        assert_eq!(parse_line(line), None, "{line:?}");
    }
}

#[test]
fn own_process_is_described() {
    let facts = all_facts(&AtomicBool::new(false)).unwrap();
    let own = &facts[&nix::unistd::getpid()];
    assert_eq!(own.parent, Some(nix::unistd::getppid()));
    assert!(own.memory_kib > 0);
}
