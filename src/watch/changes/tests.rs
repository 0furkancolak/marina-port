use nix::unistd::Pid;

use super::*;
use crate::listener::Owner;

fn listener(port: u16) -> Listener {
    Listener {
        port,
        address: "*".to_owned(),
        owner: Owner { pid: Pid::from_raw(7), command: "node".to_owned() },
        user: None,
        directory: None,
    }
}

#[test]
fn changes_are_marked_for_a_moment() {
    let start = Instant::now();
    let mut changes = Changes::default();
    changes.record(&[listener(80), listener(81)], &[listener(81), listener(82)], start);
    assert!(changes.is_new(&listener(82), start) && !changes.is_new(&listener(81), start));
    assert_eq!(changes.describe_closed(start).unwrap(), "closed: 80 node");

    let later = start + MARK_TIME;
    assert!(!changes.is_new(&listener(82), later));
    assert_eq!(changes.describe_closed(later), None);
}

#[test]
fn port_that_came_back_is_not_closed_any_more() {
    let start = Instant::now();
    let mut changes = Changes::default();
    changes.record(&[listener(80)], &[], start);
    changes.record(&[], &[listener(80)], start);
    assert_eq!(changes.describe_closed(start), None);
    assert!(changes.is_new(&listener(80), start));
}

#[test]
fn many_closed_ports_are_counted() {
    let start = Instant::now();
    let mut changes = Changes::default();
    changes.record(&[80, 81, 82, 83, 84].map(listener), &[], start);
    let expected = "closed: 80 node, 81 node, 82 node and 2 more";
    assert_eq!(changes.describe_closed(start).unwrap(), expected);
}
