use std::process::Stdio;

use crate::support::{ListenerProcess, closed_pipe, marina_port, stderr, stdout};

#[test]
fn lists_a_real_listener_with_its_pid() {
    let listener = ListenerProcess::start();
    let output = marina_port(&["list", &listener.port.to_string()]).output().unwrap();
    let text = stdout(&output);
    assert!(output.status.success(), "{}", stderr(&output));

    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].starts_with("PORT"), "{text}");
    let columns: Vec<_> = lines[1].split_whitespace().collect();
    assert_eq!(columns[0], listener.port.to_string());
    assert_eq!(columns[1], listener.pid().to_string());
    assert_eq!(columns.last(), Some(&"127.0.0.1"));
}

#[test]
fn filter_hides_other_ports() {
    let (wanted, other) = (ListenerProcess::start(), ListenerProcess::start());
    let everything = stdout(&marina_port(&[]).output().unwrap());
    let filtered = stdout(&marina_port(&["list", &wanted.port.to_string()]).output().unwrap());
    assert!(everything.contains(&other.pid().to_string()), "{everything}");
    assert!(!filtered.contains(&other.pid().to_string()), "{filtered}");
}

#[test]
fn invalid_port_is_a_usage_error() {
    let output = marina_port(&["list", "70000"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("not a port between 1 and 65535"));
}

#[test]
fn closed_output_is_not_a_crash() {
    for args in [&["--help"][..], &["--version"], &["list"]] {
        let output = marina_port(args).stdout(closed_pipe()).stderr(Stdio::piped()).output().unwrap();
        assert!(output.status.success(), "{args:?}");
        assert_eq!(stderr(&output), "", "{args:?}");
    }
}
