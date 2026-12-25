use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Child, Stdio};

use nix::sys::signal::Signal;

use crate::support::{
    ListenerProcess, closed_pipe, marina_port, output_of_killing_an_ancestor, run_with_input, stderr, stdout,
};

#[test]
fn confirmed_kill_sends_sigterm_and_frees_the_port() {
    let mut listener = ListenerProcess::start();
    let port = listener.port.to_string();
    // The helper stays a zombie until it is waited for, but its socket closes right away.
    let output = run_with_input(&mut marina_port(&["kill", &port]), "y\n");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGTERM as i32));

    let text = stdout(&output);
    assert!(text.contains(&format!("(PID {})? [y/N]", listener.pid())), "{text}");
    assert!(text.contains(&format!("Port {port} is free.")), "{text}");
}

#[test]
fn yes_flag_skips_the_question() {
    let mut listener = ListenerProcess::start();
    let output = run_with_input(&mut marina_port(&["kill", &listener.port.to_string(), "--yes"]), "");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stdout(&output).contains("[y/N]"));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGTERM as i32));
}

#[test]
fn nothing_happens_without_a_yes() {
    let mut listener = ListenerProcess::start();
    for input in ["n\n", "\n", ""] {
        let output = run_with_input(&mut marina_port(&["kill", &listener.port.to_string()]), input);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("no signal was sent"), "{}", stderr(&output));
        assert!(listener.is_running());
    }
}

#[test]
fn closed_output_before_the_signal_is_a_failure() {
    let mut listener = ListenerProcess::start();
    let output = marina_port(&["kill", &listener.port.to_string(), "--yes"])
        .stdout(closed_pipe())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no signal was sent"), "{}", stderr(&output));
    assert!(listener.is_running());
}

#[test]
fn process_that_ignores_sigterm_is_reported() {
    let mut listener = ListenerProcess::start_ignoring_sigterm();
    let output = marina_port(&["kill", &listener.port.to_string(), "--yes"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("is still held by"), "{}", stderr(&output));
    assert!(listener.is_running());
}

#[test]
fn unused_port_is_reported() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let output = marina_port(&["kill", &port.to_string(), "--yes"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no visible process"), "{}", stderr(&output));
}

#[test]
fn udp_port_can_be_freed() {
    let mut listener = ListenerProcess::start_with_udp();
    let output = marina_port(&["kill", &listener.port.to_string(), "--udp", "--yes"]).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGTERM as i32));
}

#[test]
fn force_asks_again_before_sigkill() {
    let mut listener = ListenerProcess::start_ignoring_sigterm();
    let output = run_with_input(&mut marina_port(&["kill", &listener.port.to_string(), "--force"]), "y\ny\n");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGKILL as i32));
    let text = stdout(&output);
    assert!(text.contains("Send SIGTERM to") && text.contains("Send SIGKILL to"), "{text}");
}

#[test]
fn force_without_the_second_yes_spares_the_process() {
    for input in ["y\nn\n", "y\n"] {
        let mut listener = ListenerProcess::start_ignoring_sigterm();
        let output =
            run_with_input(&mut marina_port(&["kill", &listener.port.to_string(), "--force"]), input);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("is still held by"), "{}", stderr(&output));
        assert!(listener.is_running());
    }
}

#[test]
fn force_and_yes_together_ask_nothing() {
    let mut listener = ListenerProcess::start_ignoring_sigterm();
    let output = marina_port(&["kill", &listener.port.to_string(), "--force", "--yes"]).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!stdout(&output).contains("[y/N]"), "{}", stdout(&output));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGKILL as i32));
}

#[test]
fn force_does_not_use_sigkill_when_sigterm_is_enough() {
    let mut listener = ListenerProcess::start();
    let output = marina_port(&["kill", &listener.port.to_string(), "--force", "--yes"]).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGTERM as i32));
}

#[test]
fn process_that_started_the_program_is_refused() {
    let output = output_of_killing_an_ancestor();
    assert!(output.status.success(), "the ancestor was killed: {output:?}");
    let text = stdout(&output);
    assert!(text.contains("refusing to signal") && text.contains("exit code 1"), "{text}");
}

#[test]
fn several_ports_are_asked_about_one_by_one() {
    let (a, b) = (ListenerProcess::start(), ListenerProcess::start());
    let (mut spared, mut closed) = if a.port < b.port { (a, b) } else { (b, a) };
    let ports = format!("{},{}", closed.port, spared.port);
    let output = run_with_input(&mut marina_port(&["kill", &ports]), "n\ny\n");
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert_eq!(text.matches("Send SIGTERM to").count(), 2, "{text}");
    assert!(stderr(&output).contains(&format!("not closed: {}", spared.port)), "{}", stderr(&output));
    assert_eq!(closed.wait_for_signal(), Some(Signal::SIGTERM as i32));
    assert!(spared.is_running());
}

#[test]
fn unused_range_is_reported() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let output = marina_port(&["kill", &format!("{port},{port}"), "--yes"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no visible process"), "{}", stderr(&output));
}

/// Reads until the question is on the screen, so the listeners have been read once by then.
fn wait_for_question(program: &mut Child) {
    let output = program.stdout.as_mut().unwrap();
    let mut text = Vec::new();
    while !text.ends_with(b"[y/N] ") {
        let mut byte = [0];
        output.read_exact(&mut byte).unwrap();
        text.extend(byte);
    }
}

#[test]
fn process_that_lost_the_port_during_the_question_is_spared() {
    let mut listener = ListenerProcess::start();
    let port = listener.port;
    let mut program = marina_port(&["kill", &port.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for_question(&mut program);
    listener.release_port();
    let _successor = TcpListener::bind(("127.0.0.1", port)).unwrap();

    program.stdin.take().unwrap().write_all(b"y\n").unwrap();
    let output = program.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("changed in the meantime, no signal was sent"), "{}", stderr(&output));
    assert!(listener.is_running());
}
