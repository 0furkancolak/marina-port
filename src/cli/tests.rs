use std::os::unix::ffi::OsStringExt;

use super::*;

fn parse_words(words: &str) -> Result<Command, Error> {
    parse(words.split_whitespace().map(OsString::from))
}

fn tcp(port: Option<u16>) -> Query {
    Query { protocol: Protocol::Tcp, port }
}

fn list(port: Option<u16>) -> Command {
    Command::List { query: tcp(port), columns: Columns::Basic, format: Format::Table }
}

fn watch(port: Option<u16>, interval: Duration) -> Command {
    Command::Watch { query: tcp(port), columns: Columns::Basic, interval }
}

fn kill(confirmation: Confirmation) -> Command {
    Command::Kill {
        endpoint: Endpoint { protocol: Protocol::Tcp, port: 80 },
        confirmation,
        escalation: Escalation::Never,
    }
}

fn assert_usage_error(words: &str) {
    let result = parse_words(words);
    assert!(matches!(result, Err(Error::Usage(_))), "{words:?} gave {result:?}");
}

#[test]
fn no_arguments_list_everything() {
    assert_eq!(parse_words("").unwrap(), list(None));
}

#[test]
fn list_accepts_a_port_with_or_without_its_name() {
    assert_eq!(parse_words("3000").unwrap(), list(Some(3000)));
    assert_eq!(parse_words("list 3000").unwrap(), list(Some(3000)));
}

#[test]
fn watch_accepts_options_in_any_order() {
    let expected = watch(Some(80), Duration::from_secs(5));
    assert_eq!(parse_words("watch 80 --interval 5").unwrap(), expected);
    assert_eq!(parse_words("watch --interval 5 80").unwrap(), expected);
    assert_eq!(parse_words("watch --interval=5 80").unwrap(), expected);
}

#[test]
fn watch_has_a_default_interval() {
    assert_eq!(parse_words("watch").unwrap(), watch(None, DEFAULT_INTERVAL));
}

#[test]
fn kill_asks_unless_told_otherwise() {
    let asking = kill(Confirmation::Ask);
    let confirmed = kill(Confirmation::AlreadyGiven);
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
        "watch --json",
        "kill 80 --json",
        "kill 80 --wide",
        "list --interval 5",
        "--udp=yes",
        "list 80 --force",
        "watch --force",
        "--unknown",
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

#[test]
fn list_options_work_with_or_without_the_command() {
    let query = Query { protocol: Protocol::Udp, port: Some(53) };
    let expected = Command::List { query, columns: Columns::Wide, format: Format::Json };
    assert_eq!(parse_words("list 53 --udp --wide --json").unwrap(), expected);
    assert_eq!(parse_words("--json 53 --wide --udp").unwrap(), expected);
}

#[test]
fn watch_and_kill_accept_udp() {
    let query = Query { protocol: Protocol::Udp, port: None };
    let watch = Command::Watch { query, columns: Columns::Wide, interval: DEFAULT_INTERVAL };
    assert_eq!(parse_words("watch --udp --wide").unwrap(), watch);
    let kill = Command::Kill {
        endpoint: Endpoint { protocol: Protocol::Udp, port: 53 },
        confirmation: Confirmation::Ask,
        escalation: Escalation::Sigkill,
    };
    assert_eq!(parse_words("kill 53 --udp --force").unwrap(), kill);
}
