use super::*;

#[test]
fn directories_belong_to_their_process() {
    let output = "p5\nfcwd\ntDIR\nn/home/me/my app\np6\nfcwd\ntDIR\nn/tmp/\\xc3\\xa7ay\n";
    let expected =
        [(Pid::from_raw(5), "/home/me/my app".to_owned()), (Pid::from_raw(6), "/tmp/çay".to_owned())];
    assert_eq!(parse(output).unwrap(), HashMap::from(expected));
}

#[test]
fn unreadable_directory_is_left_out() {
    let output = "p5\nfcwd\ntunknown\nn/proc/5/cwd (readlink: Permission denied)\n";
    assert_eq!(parse(output).unwrap(), HashMap::new());
}

#[test]
fn directory_cannot_send_terminal_control_codes() {
    let directories = parse("p5\nfcwd\ntDIR\nn/tmp/\\x1b[2J\n").unwrap();
    assert_eq!(directories[&Pid::from_raw(5)], "/tmp/\u{fffd}[2J");
}

#[test]
fn malformed_output_is_an_error() {
    assert!(parse("tDIR\nn/tmp\n").is_err());
    assert!(parse("p0\n").is_err());
}
