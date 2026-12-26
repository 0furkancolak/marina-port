use super::*;

#[cfg(windows)]
#[test]
fn ended_process_is_refused_whoever_has_its_pid_now() {
    let owner = Owner { pid: Pid::from_raw(424_242), command: crate::listener::ENDED_PROCESS.to_owned() };
    let refusal = check_allowed(&[owner]);
    assert!(matches!(refusal, Err(Error::ProtectedOwner { reason: Protection::Ended, .. })));
}

#[test]
fn system_own_and_parent_processes_are_protected() {
    let own_pid = Pid::from_raw(50);
    let ancestors = [Pid::from_raw(40), Pid::from_raw(30), FIRST_PROCESS, Pid::from_raw(0)];
    let protection_of = |pid| protection(Pid::from_raw(pid), own_pid, &ancestors);
    assert_eq!(protection_of(FIRST_PROCESS.as_raw()), Some(Protection::FirstProcess));
    assert_eq!(protection_of(50), Some(Protection::ThisProgram));
    assert_eq!(protection_of(40), Some(Protection::Ancestor));
    assert_eq!(protection_of(30), Some(Protection::Ancestor));
    assert_eq!(protection_of(60), None);
}
