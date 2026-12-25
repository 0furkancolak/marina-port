use super::*;

#[test]
fn line_is_split_after_its_first_letter() {
    assert_eq!(split_line("n*:80"), Some(('n', "*:80")));
    assert_eq!(split_line("f"), Some(('f', "")));
    assert_eq!(split_line(""), None);
}

#[test]
fn only_positive_pids_are_accepted() {
    assert_eq!(parse_pid("42").unwrap(), Pid::from_raw(42));
    for text in ["0", "-1", "", "4x", "99999999999"] {
        assert!(parse_pid(text).is_err(), "{text:?}");
    }
}
