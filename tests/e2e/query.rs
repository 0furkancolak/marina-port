//! The options of `list`: `--udp`, `--json`, `--wide` and the exit code of a port query.

use std::net::{TcpListener, UdpSocket};
#[cfg(unix)]
use std::process::Command;
use std::process::Output;
use std::{env, process};

use crate::support::{marina_port, stderr, stdout};

const EXIT_PORT_FREE: i32 = 3;

fn run(args: &[&str]) -> Output {
    marina_port(args).output().unwrap()
}

/// These tests hold the ports themselves, so the expected owner is this process.
fn own_pid() -> String {
    process::id().to_string()
}

#[test]
fn port_query_tells_held_from_free_by_exit_code() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    assert_eq!(run(&[&port]).status.code(), Some(0));

    drop(socket);
    let output = run(&[&port]);
    assert_eq!(output.status.code(), Some(EXIT_PORT_FREE), "{}", stderr(&output));
    assert!(stdout(&output).contains("No visible process"), "{}", stdout(&output));
    assert_eq!(run(&[&port, "--json"]).status.code(), Some(EXIT_PORT_FREE));
}

#[test]
fn udp_ports_are_listed_only_with_the_option() {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let udp = run(&["list", &port, "--udp"]);
    assert_eq!(udp.status.code(), Some(0), "{}", stderr(&udp));
    assert!(stdout(&udp).contains(&own_pid()), "{}", stdout(&udp));
    assert!(!stdout(&run(&["list", &port])).contains(&own_pid()));
}

#[test]
fn json_describes_the_listener() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    let text = stdout(&run(&["--json", &port.to_string()]));
    let start = format!(r#"[{{"port":{port},"protocol":"tcp","pid":{},"process":""#, own_pid());
    assert!(text.starts_with(&start), "{text}");
    assert!(text.ends_with("\",\"address\":\"127.0.0.1\"}]\n"), "{text}");
}

#[test]
fn json_of_a_free_port_is_an_empty_array() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string();
    assert_eq!(stdout(&run(&[&port, "--json"])), "[]\n");
}

#[cfg(unix)]
fn own_user() -> String {
    stdout(&Command::new("id").arg("-un").output().unwrap()).trim().to_owned()
}

#[cfg(windows)]
fn own_user() -> String {
    env::var("USERNAME").unwrap()
}

fn own_directory() -> String {
    let directory = env::current_dir().unwrap();
    // Windows would add a prefix that people do not write.
    let directory = if cfg!(windows) { directory } else { directory.canonicalize().unwrap() };
    directory.display().to_string()
}

#[test]
fn wide_adds_user_and_directory_but_never_arguments() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let user = own_user();
    let directory = own_directory();

    let wide = stdout(&run(&[&port, "--wide"]));
    let columns: Vec<_> = wide.lines().next().unwrap().split_whitespace().collect();
    assert_eq!(columns, ["PORT", "PID", "PROCESS", "USER", "ADDRESS", "DIRECTORY"]);
    let row: Vec<_> = wide.lines().nth(1).unwrap().split_whitespace().collect();
    assert!(row.contains(&user.as_str()) && row.contains(&directory.as_str()), "{wide}");

    let json = stdout(&run(&[&port, "--wide", "--json"]));
    assert!(json.contains(&format!(r#""user":"{user}""#)), "{json}");
    let directory = directory.replace('\\', r"\\");
    assert!(json.contains(&format!(r#""directory":"{directory}""#)), "{json}");

    let executable = env::args().next().unwrap();
    for text in [wide, json, stdout(&run(&[&port]))] {
        assert!(!text.contains(&executable), "the command line leaked: {text}");
    }
}
