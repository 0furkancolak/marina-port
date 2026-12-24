use std::os::unix::ffi::OsStringExt;

use super::*;

fn parse_words(words: &str) -> Result<Command, Error> {
    parse(words.split_whitespace().map(OsString::from))
}

fn assert_usage_error(words: &str) {
    let result = parse_words(words);
    assert!(matches!(result, Err(Error::Usage(_))), "{words:?} gave {result:?}");
}

#[test]
fn no_arguments_list_everything() {
    assert_eq!(parse_words("").unwrap(), Command::List { port: None });
}

#[test]
fn list_accepts_a_port_with_or_without_its_name() {
    assert_eq!(parse_words("3000").unwrap(), Command::List { port: Some(3000) });
    assert_eq!(parse_words("list 3000").unwrap(), Command::List { port: Some(3000) });
}

#[test]
fn watch_accepts_options_in_any_order() {
    let expected = Command::Watch { port: Some(80), interval: Duration::from_secs(5) };
    assert_eq!(parse_words("watch 80 --interval 5").unwrap(), expected);
    assert_eq!(parse_words("watch --interval 5 80").unwrap(), expected);
    assert_eq!(parse_words("watch --interval=5 80").unwrap(), expected);
}

#[test]
fn watch_has_a_default_interval() {
    assert_eq!(parse_words("watch").unwrap(), Command::Watch { port: None, interval: DEFAULT_INTERVAL });
}

#[test]
fn kill_asks_unless_told_otherwise() {
    let asking = Command::Kill { port: 80, confirmation: Confirmation::Ask };
    let confirmed = Command::Kill { port: 80, confirmation: Confirmation::AlreadyGiven };
    assert_eq!(parse_words("kill 80").unwrap(), asking);
    assert_eq!(parse_words("kill 80 --yes").unwrap(), confirmed);
    assert_eq!(parse_words("kill -y 80").unwrap(), confirmed);
}

#[test]
fn help_wins_over_other_arguments() {
    assert_eq!(parse_words("kill 80 --yes --help").unwrap(), Command::Help);
    assert_eq!(parse_words("--version").unwrap(), Command::Version);
}

#[test]
fn invalid_arguments_are_rejected() {
    for words in [
        "nope",
        "70000",
        "3000 3001",
        "3000 kill",
        "kill",
        "kill --yes",
        "kill 0",
        "kill 65536",
        "kill -1",
        "kill 80 81",
        "list abc",
        "list 80 --yes",
        "watch --interval",
        "watch --interval 0",
        "watch --interval=",
        "watch --interval=0",
        "watch --interval=5=5",
        "watch --intervals=5",
        "kill 80 --yes=1",
        "watch --interval 3601",
        "watch --interval 1.5",
    ] {
        assert_usage_error(words);
    }
}

#[test]
fn non_utf8_argument_is_rejected() {
    let result = parse([OsString::from_vec(vec![0xff])].into_iter());
    assert!(matches!(result, Err(Error::Usage(_))));
}
