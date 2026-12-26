//! `connections` and `info`.

use std::net::{TcpListener, TcpStream};
use std::process::{self, Output};

use crate::support::{ListenerProcess, marina_port, stderr, stdout};

const EXIT_NOTHING_FOUND: i32 = 3;

fn run(args: &[&str]) -> Output {
    marina_port(args).output().unwrap()
}

fn free_port() -> String {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string()
}

#[test]
fn connections_show_both_ends() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(server.local_addr().unwrap()).unwrap();
    let _accepted = server.accept().unwrap();
    let server_port = server.local_addr().unwrap().port();
    let client_port = client.local_addr().unwrap().port();

    let output = run(&["connections", &server_port.to_string()]);
    let table = stdout(&output);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(table.starts_with("STATE"), "{table}");
    // The filter accepts either end, so the client and the server side both appear. Rows of other
    // processes may appear, too: the port can be in use on another address, and on macOS a child
    // that a parallel test starts can inherit a socket before it is marked close-on-exec.
    let own_pid = process::id().to_string();
    let is_own_row = |line: &&str| line.split_whitespace().take(2).eq(["ESTABLISHED", own_pid.as_str()]);
    assert_eq!(table.lines().filter(is_own_row).count(), 2, "{table}");
    assert!(table.contains(&format!("127.0.0.1:{client_port}")), "{table}");

    let json = stdout(&run(&["connections", &client_port.to_string(), "--json"]));
    let side = format!(
        r#""local_address":"127.0.0.1","local_port":{client_port},"remote_address":"127.0.0.1","remote_port":{server_port}"#
    );
    assert!(json.contains(&side), "{json}");
}

#[test]
fn listener_alone_is_not_a_connection() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let output = run(&["connections", &server.local_addr().unwrap().port().to_string()]);
    assert_eq!(output.status.code(), Some(EXIT_NOTHING_FOUND), "{}", stdout(&output));
}

#[test]
fn info_describes_the_process() {
    let socket = TcpListener::bind("0.0.0.0:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let output = run(&["info", &port]);
    let text = stdout(&output);
    assert!(output.status.success(), "{}", stderr(&output));
    for label in ["Port", "Address", "Process", "User", "Directory", "Running for", "Memory", "Parent"] {
        assert!(text.lines().any(|line| line.starts_with(label)), "{label} is missing: {text}");
    }
    assert!(text.contains(&format!("(PID {})", process::id())), "{text}");
    assert!(text.contains("exposed"), "{text}");
    assert!(!text.contains(&std::env::args().next().unwrap()), "the command line leaked: {text}");

    let json = stdout(&run(&["info", &port, "--json"]));
    assert!(json.contains(r#""uptime_seconds":"#) && json.contains(r#""memory_kib":"#), "{json}");
}

#[test]
fn info_names_the_parent_but_no_arguments() {
    let listener = ListenerProcess::start();
    let port = listener.port.to_string();
    let text = stdout(&run(&["info", &port]));
    let json = stdout(&run(&["info", &port, "--json"]));
    let parent = text.lines().find(|line| line.starts_with("Parent")).unwrap();
    assert!(parent.ends_with(&format!("(PID {})", process::id())), "{text}");
    assert!(json.contains(&format!(r#""parent_pid":{}"#, process::id())), "{json}");
    for output in [text, json] {
        assert!(!output.contains("listener_process"), "the arguments leaked: {output}");
    }
}

#[test]
fn info_of_a_free_port_finds_nothing() {
    let output = run(&["info", &free_port()]);
    assert_eq!(output.status.code(), Some(EXIT_NOTHING_FOUND), "{}", stderr(&output));
    assert!(stdout(&output).contains("No visible process"));
}
