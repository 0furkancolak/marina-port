use nix::unistd::Pid;

use super::*;
use crate::listener::Owner;

fn printed(listeners: &[Listener], port: Option<u16>) -> String {
    let mut out = Vec::new();
    print(&mut out, listeners, port).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn columns_are_aligned() {
    let listener = |port, pid, command: &str| Listener {
        port,
        address: "*".to_owned(),
        owner: Owner { pid: Pid::from_raw(pid), command: command.to_owned() },
    };
    let expected = "\
PORT   PID    PROCESS        ADDRESS
80     7      çay            *
50000  12345  Google Chrome  *
";
    assert_eq!(printed(&[listener(80, 7, "çay"), listener(50000, 12345, "Google Chrome")], None), expected);
}

#[test]
fn empty_list_says_so() {
    assert_eq!(printed(&[], Some(81)), "No visible process listens on TCP port 81.\n");
}
