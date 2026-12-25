use nix::unistd::Pid;

use super::*;

fn connection() -> Connection {
    let peer = |address: &str, port| Peer { address: address.to_owned(), port };
    Connection {
        local: peer("127.0.0.1", 50000),
        remote: peer("[::1]", 5432),
        state: Some("ESTABLISHED".to_owned()),
        owner: Owner { pid: Pid::from_raw(7), command: "Node".to_owned() },
    }
}

#[test]
fn either_end_matches_a_port() {
    let query = |port| Query { ports: Some(Ports::single(port)), ..Query::all(Protocol::Tcp) };
    assert!(connection().matches(&query(50000)));
    assert!(connection().matches(&query(5432)));
    assert!(!connection().matches(&query(80)));
    let other_process = Query { process: Some("python".to_owned()), ..query(5432) };
    assert!(!connection().matches(&other_process));
}

#[test]
fn table_shows_both_ends() {
    let mut out = Vec::new();
    print_table(&mut out, &[connection()], Protocol::Tcp).unwrap();
    let expected = "\
STATE        PID  PROCESS  LOCAL            REMOTE
ESTABLISHED  7    Node     127.0.0.1:50000  [::1]:5432
";
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}
