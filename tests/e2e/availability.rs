//! `free` and `wait`.

use std::net::TcpListener;
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::{marina_port, stderr, stdout};

fn listen() -> (TcpListener, String) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    (socket, port)
}

fn start_waiting(port: &str, until: &str) -> Child {
    marina_port(&["wait", port, "--until", until, "--timeout", "20"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn assert_still_waiting(child: &mut Child) {
    thread::sleep(Duration::from_millis(600));
    assert!(child.try_wait().unwrap().is_none(), "it did not wait");
}

#[test]
fn free_skips_a_held_port() {
    let (_socket, held) = listen();
    let output = marina_port(&["free", "--from", &held]).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let found: u16 = stdout(&output).trim_end().parse().unwrap();
    assert!(found > held.parse().unwrap(), "{found}");
}

#[test]
fn free_fails_when_every_port_is_held() {
    // Another process may hold the last port already, which is just as good for this test.
    let _socket = TcpListener::bind("127.0.0.1:65535");
    let output = marina_port(&["free", "--from", "65535"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no free port"), "{}", stderr(&output));
}

#[test]
fn wait_ends_when_the_port_opens() {
    let (socket, port) = listen();
    drop(socket);
    let mut child = start_waiting(&port, "open");
    assert_still_waiting(&mut child);
    let _socket = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), format!("TCP port {port} is open.\n"));
}

#[test]
fn wait_ends_when_the_port_becomes_free() {
    let (socket, port) = listen();
    let mut child = start_waiting(&port, "free");
    assert_still_waiting(&mut child);
    drop(socket);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), format!("TCP port {port} is free.\n"));
}

#[test]
fn wait_gives_up_after_the_timeout() {
    let (_socket, port) = listen();
    let started = Instant::now();
    let output = marina_port(&["wait", &port, "--until=free", "--timeout=1"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("was not free within 1 second"), "{}", stderr(&output));
    assert!(started.elapsed() >= Duration::from_secs(1));
}
