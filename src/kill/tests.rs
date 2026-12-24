use super::*;

fn owner(pid: i32) -> Owner {
    Owner { pid: Pid::from_raw(pid), command: "node".to_owned() }
}

fn answer(input: &[u8]) -> bool {
    confirm(&[owner(42)], &mut &*input, &mut Vec::new()).unwrap()
}

#[test]
fn only_a_clear_yes_confirms() {
    for yes in ["y\n", "Y\n", "yes\n", " YES \r\n", "y"] {
        assert!(answer(yes.as_bytes()), "{yes:?}");
    }
    for no in ["", "\n", "n\n", "no\n", "yep\n", "\ny\n"] {
        assert!(!answer(no.as_bytes()), "{no:?}");
    }
    assert!(!answer(&[0xff, b'\n']));
}

#[test]
fn endless_answer_is_not_read_to_the_end() {
    let mut endless = io::BufReader::new(io::repeat(b'y'));
    assert!(!confirm(&[owner(42)], &mut endless, &mut Vec::new()).unwrap());
}

#[test]
fn question_names_every_target() {
    let mut out = Vec::new();
    confirm(&[owner(42), owner(43)], &mut &b""[..], &mut out).unwrap();
    assert_eq!(out, b"Send SIGTERM to node (PID 42), node (PID 43)? [y/N] ");
}

#[test]
fn first_process_is_never_a_target() {
    assert!(matches!(
        check_targets(Protocol::Tcp, 22, &[owner(42), owner(1)]),
        Err(Error::ProtectedOwner(_))
    ));
    assert!(matches!(check_targets(Protocol::Tcp, 22, &[]), Err(Error::NoListener { port: 22, .. })));
    assert!(check_targets(Protocol::Tcp, 22, &[owner(42)]).is_ok());
}
