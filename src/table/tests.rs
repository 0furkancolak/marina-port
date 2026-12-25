use nix::unistd::Pid;

use super::*;
use crate::listener::{Owner, Protocol};
use crate::ports::Ports;

fn wide() -> Columns {
    let mut columns = Columns::basic();
    columns.add_wide();
    columns
}

fn printed(listeners: &[Listener], port: Option<u16>, columns: Columns) -> String {
    let query = Query { ports: port.map(Ports::single), ..Query::all(Protocol::Tcp) };
    let mut out = Vec::new();
    print(&mut out, listeners, &query, &columns).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn columns_are_aligned() {
    let listener = |port, pid, command: &str| Listener {
        port,
        address: "*".to_owned(),
        owner: Owner { pid: Pid::from_raw(pid), command: command.to_owned() },
        user: None,
        directory: None,
    };
    let expected = "\
PORT   PID    PROCESS        ADDRESS
80     7      çay            *
50000  12345  Google Chrome  *
";
    assert_eq!(
        printed(&[listener(80, 7, "çay"), listener(50000, 12345, "Google Chrome")], None, Columns::basic()),
        expected
    );
}

#[test]
fn empty_list_says_so() {
    assert_eq!(printed(&[], Some(81), Columns::basic()), "No visible process listens on TCP port 81.\n");
}

#[test]
fn wide_table_marks_what_is_unknown() {
    let owner = Owner { pid: Pid::from_raw(7), command: "node".to_owned() };
    let listener =
        Listener { port: 80, address: "*".to_owned(), owner, user: Some("me".to_owned()), directory: None };
    let expected = "\
PORT  PID  PROCESS  USER  ADDRESS  DIRECTORY
80    7    node     me    *        -
";
    assert_eq!(printed(&[listener], None, wide()), expected);
}

#[test]
fn notes_name_the_usual_service_and_exposure() {
    let note = |port, address: &str| {
        let owner = Owner { pid: Pid::from_raw(7), command: "x".to_owned() };
        let listener = Listener { port, address: address.to_owned(), owner, user: None, directory: None };
        Column::Notes.cell(&listener)
    };
    assert_eq!(note(5432, "*"), "postgres, exposed");
    assert_eq!(note(5432, "127.0.0.1"), "postgres");
    assert_eq!(note(3001, "127.0.0.1"), "");
}

#[test]
fn empty_message_repeats_what_was_asked() {
    let query = Query {
        ports: Some(Ports::parse("80,3000-3010").unwrap()),
        process: Some("node".to_owned()),
        exposure: Exposure::ExposedOnly,
        ..Query::all(Protocol::Tcp)
    };
    let expected = "No visible process matching \"node\" listens on TCP ports 80,3000-3010 and is exposed.";
    assert_eq!(empty_message(&query), expected);
    assert_eq!(empty_message(&Query::all(Protocol::Udp)), "No visible process listens on a UDP port.");
}
