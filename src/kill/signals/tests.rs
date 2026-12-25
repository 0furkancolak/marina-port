use super::*;

#[test]
fn system_own_and_parent_processes_are_protected() {
    let own_pid = Pid::from_raw(50);
    let ancestors = [Pid::from_raw(40), Pid::from_raw(30), Pid::from_raw(1), Pid::from_raw(0)];
    let protection_of = |pid| protection(Pid::from_raw(pid), own_pid, &ancestors);
    assert_eq!(protection_of(1), Some(Protection::FirstProcess));
    assert_eq!(protection_of(50), Some(Protection::ThisProgram));
    assert_eq!(protection_of(40), Some(Protection::Ancestor));
    assert_eq!(protection_of(30), Some(Protection::Ancestor));
    assert_eq!(protection_of(60), None);
}
