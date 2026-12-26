#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;
#[cfg(windows)]
use std::os::windows::ffi::OsStringExt;

use super::*;
use crate::listener::Exposure;

fn parse_words(words: &str) -> Result<Command, Error> {
    parse(words.split_whitespace().map(OsString::from))
}

fn wide() -> Columns {
    let mut columns = Columns::basic();
    columns.add_wide();
    columns
}

fn tcp(port: Option<u16>) -> Query {
    Query { ports: port.map(Ports::single), ..Query::all(Protocol::Tcp) }
}

fn list(port: Option<u16>) -> Command {
    Command::List {
        query: tcp(port),
        columns: Columns::basic(),
        grouping: Grouping::ByListener,
        format: Format::Table,
    }
}

fn watch(port: Option<u16>, interval: Duration) -> Command {
    Command::Watch { query: tcp(port), columns: Columns::basic(), interval }
}

fn kill(confirmation: Confirmation) -> Command {
    Command::Kill {
        protocol: Protocol::Tcp,
        ports: Ports::single(80),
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
    assert_eq!(parse_words("watch").unwrap(), watch(None, Duration::from_secs(2)));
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
        "free 3000",
        "info",
        "info --udp",
        "info 80 --wide",
        "connections --exposed",
        "free --from 3000-3010",
        "free --from 0",
        "wait",
        "wait 80,81",
        "wait 80 --until closed",
        "wait 80 --timeout 0",
        "wait 80 --timeout 86401",
        "open",
        "open 80-81",
        "open 80 --udp",
        "3000-2999",
        "80,,81",
        "--process",
        "--process=",
        "--notes --group",
        "watch --group",
        "kill 80 --process node",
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
    #[cfg(unix)]
    let argument = OsString::from_vec(vec![0xff]);
    #[cfg(windows)]
    let argument = OsString::from_wide(&[0xd800]);
    let result = parse([argument].into_iter());
    assert!(matches!(result, Err(Error::Usage(_))));
}

#[test]
fn list_options_work_with_or_without_the_command() {
    let query = Query { ports: Some(Ports::single(53)), ..Query::all(Protocol::Udp) };
    let expected =
        Command::List { query, columns: wide(), grouping: Grouping::ByListener, format: Format::Json };
    assert_eq!(parse_words("list 53 --udp --wide --json").unwrap(), expected);
    assert_eq!(parse_words("--json 53 --wide --udp").unwrap(), expected);
}

#[test]
fn watch_and_kill_accept_udp() {
    let query = Query::all(Protocol::Udp);
    let watch = Command::Watch { query, columns: wide(), interval: Duration::from_secs(2) };
    assert_eq!(parse_words("watch --udp --wide").unwrap(), watch);
    let kill = Command::Kill {
        protocol: Protocol::Udp,
        ports: Ports::single(53),
        confirmation: Confirmation::Ask,
        escalation: Escalation::Sigkill,
    };
    assert_eq!(parse_words("kill 53 --udp --force").unwrap(), kill);
}

#[test]
fn query_options_are_combined() {
    let query = Query {
        protocol: Protocol::Tcp,
        ports: Some(Ports::parse("80,3000-3010").unwrap()),
        process: Some("node".to_owned()),
        exposure: Exposure::ExposedOnly,
    };
    let command = parse_words("80,3000-3010 --process Node --exposed --group").unwrap();
    let expected = Command::List {
        query,
        columns: Columns::basic(),
        grouping: Grouping::ByProcess,
        format: Format::Table,
    };
    assert_eq!(command, expected);
}

#[test]
fn free_wait_and_open_have_defaults() {
    assert_eq!(parse_words("free").unwrap(), Command::Free { first_port: 3000 });
    assert_eq!(parse_words("open 80").unwrap(), Command::Open { port: 80 });
    let endpoint = Endpoint { protocol: Protocol::Tcp, port: 80 };
    let expected = Command::Wait { endpoint, wanted: PortState::Open, timeout: Duration::from_secs(60) };
    assert_eq!(parse_words("wait 80").unwrap(), expected);
    let expected = Command::Wait { endpoint, wanted: PortState::Free, timeout: Duration::from_secs(5) };
    assert_eq!(parse_words("wait 80 --until free --timeout 5").unwrap(), expected);
}

#[test]
fn info_and_connections_take_a_query() {
    let query = Query { ports: Some(Ports::single(53)), ..Query::all(Protocol::Udp) };
    let expected = Command::Info { query, format: Format::Json };
    assert_eq!(parse_words("info 53 --udp --json").unwrap(), expected);
    let query = Query { process: Some("node".to_owned()), ..Query::all(Protocol::Tcp) };
    let expected = Command::Connections { query, format: Format::Table };
    assert_eq!(parse_words("connections --process node").unwrap(), expected);
}

#[test]
fn help_and_completions_know_every_command_and_option() {
    let commands = ["list", "watch", "kill", "connections", "info", "free", "wait", "open", "completions"];
    let options = [
        LIST_OPTIONS,
        WATCH_OPTIONS,
        KILL_OPTIONS,
        CONNECTIONS_OPTIONS,
        INFO_OPTIONS,
        FREE_OPTIONS,
        WAIT_OPTIONS,
    ]
    .concat();
    for text in [HELP, Shell::Bash.script(), Shell::Zsh.script()] {
        let words: Vec<_> = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').collect();
        for name in commands.iter().chain(options.iter().filter(|option| option.starts_with("--"))) {
            assert!(words.contains(name), "{name} is missing in {text}");
        }
    }
    let fish = Shell::Fish.script();
    for command in commands {
        assert!(fish.contains(&format!("-a {command} ")), "{command} is missing in {fish}");
    }
    for option in options.iter().filter_map(|option| option.strip_prefix("--")) {
        assert!(fish.contains(&format!("-l {option} ")), "{option} is missing in {fish}");
    }
}
