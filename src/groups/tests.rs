use nix::unistd::Pid;

use super::*;
use crate::listener::Protocol;

fn listener(port: u16, address: &str, pid: i32) -> Listener {
    Listener {
        port,
        address: address.to_owned(),
        owner: Owner { pid: Pid::from_raw(pid), command: "node".to_owned() },
        user: Some("me".to_owned()),
        directory: None,
    }
}

#[test]
fn ports_are_collected_per_process_without_repeats() {
    let listeners =
        [listener(80, "*", 7), listener(80, "[::1]", 7), listener(81, "*", 8), listener(443, "*", 7)];
    let mut out = Vec::new();
    print_table(&mut out, &listeners, &Query::all(Protocol::Tcp), &Columns::basic()).unwrap();
    let expected = "\
PID  PROCESS  PORTS
7    node     80, 443
8    node     81
";
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}

#[test]
fn wide_groups_add_user_and_directory() {
    let mut columns = Columns::basic();
    columns.add_wide();
    let mut out = Vec::new();
    print_json(&mut out, &[listener(80, "*", 7)], &Query::all(Protocol::Tcp), &columns).unwrap();
    let expected =
        r#"[{"pid":7,"process":"node","protocol":"tcp","ports":[80],"user":"me","directory":null}]"#;
    assert_eq!(String::from_utf8(out).unwrap().trim_end(), expected);
}
