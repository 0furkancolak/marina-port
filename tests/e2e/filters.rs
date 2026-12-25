//! Choosing listeners by port range, process name and exposure, and showing them grouped.

use std::net::TcpListener;
use std::process::{self, Output};

use crate::support::{marina_port, stderr, stdout};

const EXIT_NOTHING_FOUND: i32 = 3;

fn run(args: &[&str]) -> Output {
    marina_port(args).output().unwrap()
}

fn listen(address: &str) -> (TcpListener, u16) {
    let socket = TcpListener::bind(address).unwrap();
    let port = socket.local_addr().unwrap().port();
    (socket, port)
}

fn listed_ports(output: &Output) -> Vec<u16> {
    assert!(output.status.success(), "{}{}", stdout(output), stderr(output));
    let text = stdout(output);
    text.lines().skip(1).map(|line| line.split_whitespace().next().unwrap().parse().unwrap()).collect()
}

/// The first 15 characters, which is all that Linux keeps of a process name.
fn own_process_name() -> String {
    let path = std::env::current_exe().unwrap();
    path.file_name().unwrap().to_string_lossy().chars().take(15).collect()
}

#[test]
fn port_lists_and_ranges_choose_several_ports() {
    let ((_a, a), (_b, b), (_c, c)) = (listen("127.0.0.1:0"), listen("127.0.0.1:0"), listen("127.0.0.1:0"));
    let mut both = vec![a, b];
    both.sort_unstable();
    assert_eq!(listed_ports(&run(&[&format!("{a},{b}")])), both);

    let range = listed_ports(&run(&[&format!("{}-{}", both[0], both[1])]));
    assert!(range.contains(&a) && range.contains(&b), "{range:?}");
    assert_eq!(range.contains(&c), (both[0]..=both[1]).contains(&c), "{range:?}");
}

#[test]
fn process_name_filters_the_list() {
    let (_socket, port) = listen("127.0.0.1:0");
    let name = own_process_name().to_uppercase();
    let own = run(&["--process", &name]);
    assert!(listed_ports(&own).contains(&port));
    let pid = process::id().to_string();
    assert!(stdout(&own).lines().any(|line| line.split_whitespace().nth(1) == Some(&pid)));

    let missing = run(&["list", "--process=no-such-process"]);
    assert_eq!(missing.status.code(), Some(EXIT_NOTHING_FOUND));
}

#[test]
fn exposed_hides_loopback_listeners() {
    let (_local, local) = listen("127.0.0.1:0");
    let (_open, open) = listen("0.0.0.0:0");
    let ports = listed_ports(&run(&["--exposed"]));
    assert!(ports.contains(&open) && !ports.contains(&local), "{ports:?}");
}

#[test]
fn notes_mark_exposed_listeners() {
    let (_open, open) = listen("0.0.0.0:0");
    let table = stdout(&run(&[&open.to_string(), "--notes"]));
    assert!(table.lines().next().unwrap().ends_with("NOTES"), "{table}");
    assert!(table.lines().nth(1).unwrap().ends_with("exposed"), "{table}");
    let json = stdout(&run(&[&open.to_string(), "--notes", "--json"]));
    assert!(json.contains(r#""service":null,"exposed":true"#), "{json}");
}

#[test]
fn group_shows_one_row_per_process() {
    let ((_a, a), (_b, b)) = (listen("127.0.0.1:0"), listen("127.0.0.1:0"));
    let ports = format!("{},{}", a.min(b), a.max(b));
    let table = stdout(&run(&[&ports, "--group"]));
    assert_eq!(table.lines().count(), 2, "{table}");
    assert!(table.lines().nth(1).unwrap().ends_with(&ports.replace(',', ", ")), "{table}");
    let json = stdout(&run(&[&ports, "--group", "--json"]));
    assert!(json.contains(&format!(r#""ports":[{ports}]"#)), "{json}");
}
