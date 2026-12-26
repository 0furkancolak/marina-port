use super::*;
use crate::os::Pid;

fn owner(pid: i32) -> Owner {
    Owner { pid: Pid::from_raw(pid), command: "node".to_owned() }
}

fn answer(input: &[u8]) -> bool {
    ask(FIRST_SIGNAL, &[owner(42)], &mut &*input, &mut Vec::new()).unwrap()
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
    assert!(!ask(FIRST_SIGNAL, &[owner(42)], &mut endless, &mut Vec::new()).unwrap());
}

#[test]
fn question_names_every_target() {
    let mut out = Vec::new();
    ask(FIRST_SIGNAL, &[owner(42), owner(43)], &mut &b""[..], &mut out).unwrap();
    let expected = format!("{} node (PID 42), node (PID 43)? [y/N] ", os::request(FIRST_SIGNAL));
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}
