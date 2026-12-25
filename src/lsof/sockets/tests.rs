use super::*;

/// Captured from lsof 4.91 on macOS 27.3. Only the user name was replaced.
const MACOS_SAMPLE: &str = include_str!("samples/macos.txt");

/// Captured from lsof 4.95 on Linux.
const LINUX_SAMPLE: &str = include_str!("samples/linux.txt");

fn listener(port: u16, address: &str, pid: i32, command: &str) -> Listener {
    let owner = Owner { pid: Pid::from_raw(pid), command: command.to_owned() };
    Listener { port, address: address.to_owned(), owner, user: None, directory: None }
}

fn parse_tcp(output: &str) -> Result<Vec<Listener>, Error> {
    parse_listeners(output, Protocol::Tcp)
}

fn parse_command(command: &str) -> String {
    let output = format!("p1\nc{command}\nf3\nn*:80\nTST=LISTEN\n");
    parse_tcp(&output).unwrap().remove(0).owner.command
}

fn assert_unexpected(output: &str) {
    let result = parse_tcp(output);
    assert!(matches!(result, Err(Error::UnexpectedLsofOutput(_))), "{output:?} gave {result:?}");
}

#[test]
fn macos_sample_is_sorted_and_free_of_duplicates() {
    let expected = [
        listener(5000, "*", 883, "AirPlay Receiver"),
        listener(7000, "*", 883, "AirPlay Receiver"),
        listener(52974, "*", 645, "rapportd"),
        listener(59110, "127.0.0.1", 25274, "Harbor Helper (Test)"),
        listener(59110, "[::1]", 25274, "Harbor Helper (Test)"),
        listener(59113, "127.0.0.1", 25275, "çay bardağı"),
        listener(59113, "[::1]", 25275, "çay bardağı"),
    ]
    .map(|listener| Listener { user: Some("user".to_owned()), ..listener });
    assert_eq!(parse_tcp(MACOS_SAMPLE).unwrap(), expected);
}

#[test]
fn linux_sample() {
    let expected =
        [listener(35687, "127.0.0.1", 25479, "python3"), listener(46487, "127.0.0.1", 370, "claude")];
    assert_eq!(parse_tcp(LINUX_SAMPLE).unwrap(), expected);
}

#[test]
fn empty_output_has_no_listeners() {
    assert_eq!(parse_tcp("").unwrap(), []);
}

#[test]
fn sockets_in_other_states_are_skipped() {
    let output = "p5\ncssh\nf3\nn10.0.0.2:50000->10.0.0.3:22\nTST=ESTABLISHED\nf4\nn*:22\nTST=LISTEN\n";
    assert_eq!(parse_tcp(output).unwrap(), [listener(22, "*", 5, "ssh")]);
}

#[test]
fn socket_without_a_port_is_skipped() {
    assert_eq!(parse_tcp("p5\ncx\nf3\nn*:*\nTST=LISTEN\n").unwrap(), []);
}

#[test]
fn unknown_fields_are_ignored() {
    let output = "p5\ncx\nf3\ntIPv4\nPTCP\nn*:80\nTST=LISTEN\n";
    assert_eq!(parse_tcp(output).unwrap(), [listener(80, "*", 5, "x")]);
}

#[test]
fn command_escapes_are_decoded() {
    assert_eq!(parse_command(r"Google\x20Chrome"), "Google Chrome");
    assert_eq!(parse_command(r"\xc3\xa7ay"), "çay");
    assert_eq!(parse_command(r"back\\x20slash"), r"back\x20slash");
    assert_eq!(parse_command(r"odd\xzz\"), r"odd\xzz\");
    assert_eq!(parse_command(r"cut\x2"), r"cut\x2");
    assert_eq!(parse_command(r"\xç"), r"\xç");
}

#[test]
fn command_cannot_send_terminal_control_codes() {
    assert_eq!(parse_command(r"\x1b[2J"), "\u{fffd}[2J");
    assert_eq!(parse_command("\u{1b}[2J"), "\u{fffd}[2J");
}

#[test]
fn malformed_output_is_an_error() {
    for output in [
        "p0\n",
        "p-1\n",
        "pabc\n",
        "p99999999999\n",
        "n*:80\n",
        "TST=LISTEN\n",
        "f3\nn*:80\nTST=LISTEN\n",
        "p5\nf3\nn*:80\nTST=LISTEN\n",
        "p5\ncx\nf3\nTST=LISTEN\n",
        "p5\ncx\nf3\nnnoport\nTST=LISTEN\n",
        "p5\ncx\nf3\nn*:0\nTST=LISTEN\n",
        "p5\ncx\nf3\nn*:65536\nTST=LISTEN\n",
    ] {
        assert_unexpected(output);
    }
}

#[test]
fn user_belongs_to_its_process() {
    let output = "p5\ncx\nLayşe\nf3\nn*:80\nTST=LISTEN\np6\ncy\nf3\nn*:81\nTST=LISTEN\n";
    let users: Vec<_> = parse_tcp(output).unwrap().into_iter().map(|listener| listener.user).collect();
    assert_eq!(users, [Some("ayşe".to_owned()), None]);
}

#[test]
fn udp_sockets_connected_to_one_peer_are_skipped() {
    let output = "p5\ncdns\nf3\nn127.0.0.1:53\nTQR=0\nf4\nn127.0.0.1:46061->127.0.0.1:53\nf5\nn*:*\n";
    assert_eq!(parse_listeners(output, Protocol::Udp).unwrap(), [listener(53, "127.0.0.1", 5, "dns")]);
}

#[test]
fn connections_have_two_ends_and_a_state() {
    let output = "p5\ncnode\nf3\nn[::1]:50000->[::1]:5432\nTST=ESTABLISHED\nTQR=0\nf4\nn*:80\nTST=LISTEN\n";
    let peer = |port| Peer { port, address: "[::1]".to_owned() };
    let expected = Connection {
        local: peer(50000),
        remote: peer(5432),
        state: Some("ESTABLISHED".to_owned()),
        owner: Owner { pid: Pid::from_raw(5), command: "node".to_owned() },
    };
    assert_eq!(parse_connections(output).unwrap(), [expected]);
}

#[test]
fn malformed_connections_are_an_error() {
    for name in ["a->b", "127.0.0.1:1->127.0.0.1", "127.0.0.1:x->127.0.0.1:1"] {
        let output = format!("p5\ncnode\nf3\nn{name}\nTST=ESTABLISHED\n");
        assert!(parse_connections(&output).is_err(), "{name:?}");
    }
}
