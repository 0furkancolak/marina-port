use nix::unistd::Pid;

use super::*;
use crate::listener::{Owner, Protocol};

fn printed(listeners: &[Listener], port: Option<u16>, columns: Columns) -> String {
    let mut out = Vec::new();
    print(&mut out, listeners, Query { protocol: Protocol::Tcp, port }, columns).unwrap();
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
        printed(&[listener(80, 7, "çay"), listener(50000, 12345, "Google Chrome")], None, Columns::Basic),
        expected
    );
}

#[test]
fn empty_list_says_so() {
    assert_eq!(printed(&[], Some(81), Columns::Basic), "No visible process listens on TCP port 81.\n");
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
    assert_eq!(printed(&[listener], None, Columns::Wide), expected);
}
