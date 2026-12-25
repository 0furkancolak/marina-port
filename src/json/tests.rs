use nix::unistd::Pid;

use super::*;
use crate::listener::Owner;

fn wide() -> Columns {
    let mut columns = Columns::basic();
    columns.add_wide();
    columns
}

fn printed(listeners: &[Listener], columns: Columns) -> String {
    let mut out = Vec::new();
    print(&mut out, listeners, Protocol::Udp, &columns).unwrap();
    String::from_utf8(out).unwrap()
}

fn listener(port: u16) -> Listener {
    Listener {
        port,
        address: "*".to_owned(),
        owner: Owner { pid: Pid::from_raw(7), command: "dns".to_owned() },
        user: Some("me".to_owned()),
        directory: None,
    }
}

#[test]
fn basic_objects_leave_the_wide_columns_out() {
    let expected = concat!(
        r#"[{"port":53,"protocol":"udp","pid":7,"process":"dns","address":"*"},"#,
        r#"{"port":54,"protocol":"udp","pid":7,"process":"dns","address":"*"}]"#,
        "\n"
    );
    assert_eq!(printed(&[listener(53), listener(54)], Columns::basic()), expected);
}

#[test]
fn unknown_wide_values_are_null() {
    let text = printed(&[listener(53)], wide());
    assert!(text.contains(r#""user":"me","directory":null"#), "{text}");
}

#[test]
fn special_characters_are_escaped() {
    assert_eq!(quote("a\"b\\c\n\u{1b}ç"), r#""a\"b\\c\u000a\u001bç""#);
}
