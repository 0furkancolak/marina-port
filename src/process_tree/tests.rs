use nix::unistd::getppid;

use super::*;

fn pids(numbers: &[i32]) -> Vec<Pid> {
    numbers.iter().copied().map(Pid::from_raw).collect()
}

#[test]
fn chain_goes_up_to_the_root() {
    let parents = parse("    1     0\n  20     1\n  30    20\n  31    20\n  40    30\n").unwrap();
    assert_eq!(ancestors(Pid::from_raw(40), &parents), pids(&[30, 20, 1, 0]));
}

#[test]
fn circle_ends() {
    let parents = parse("2 3\n3 4\n4 3\n").unwrap();
    assert_eq!(ancestors(Pid::from_raw(2), &parents), pids(&[3, 4]));
}

#[test]
fn malformed_output_is_not_trusted() {
    for output in ["1\n", "1 x\n", "1 0\nPID PPID\n", "1 0 5\n", "1 0\n\n"] {
        assert!(parse(output).is_none(), "{output:?}");
    }
}

#[test]
fn real_parent_is_found() {
    assert_eq!(own_ancestors().unwrap().first(), Some(&getppid()));
}
