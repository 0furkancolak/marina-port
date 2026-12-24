use super::*;

/// Written by hand from the format in Apple's lsof 4.91 source, not captured on a Mac.
const MACOS_SAMPLE: &str = include_str!("samples/macos.txt");

/// Captured from lsof 4.95 on Linux.
const LINUX_SAMPLE: &str = include_str!("samples/linux.txt");

fn listener(port: u16, address: &str, pid: i32, command: &str) -> Listener {
    let owner = Owner { pid: Pid::from_raw(pid), command: command.to_owned() };
    Listener { port, address: address.to_owned(), owner }
}

fn parse_command(command: &str) -> String {
    let output = format!("p1\nc{command}\nf3\nn*:80\nTST=LISTEN\n");
    parse(&output).unwrap().remove(0).owner.command
}

fn assert_unexpected(output: &str) {
    let result = parse(output);
    assert!(matches!(result, Err(Error::UnexpectedLsofOutput(_))), "{output:?} gave {result:?}");
}

#[test]
fn macos_sample_is_sorted_and_free_of_duplicates() {
    let expected = [
        listener(5000, "*", 498, "ControlCenter"),
        listener(5173, "[::1]", 7821, "node"),
        listener(7000, "*", 498, "ControlCenter"),
        listener(49155, "*", 412, "rapportd"),
        listener(52011, "127.0.0.1", 2210, "Code Helper (Plugin)"),
    ];
    assert_eq!(parse(MACOS_SAMPLE).unwrap(), expected);
}

#[test]
fn linux_sample() {
    let expected =
        [listener(35687, "127.0.0.1", 25479, "python3"), listener(46487, "127.0.0.1", 370, "claude")];
    assert_eq!(parse(LINUX_SAMPLE).unwrap(), expected);
}

#[test]
fn empty_output_has_no_listeners() {
    assert_eq!(parse("").unwrap(), []);
}

#[test]
fn sockets_in_other_states_are_skipped() {
    let output = "p5\ncssh\nf3\nn10.0.0.2:50000->10.0.0.3:22\nTST=ESTABLISHED\nf4\nn*:22\nTST=LISTEN\n";
    assert_eq!(parse(output).unwrap(), [listener(22, "*", 5, "ssh")]);
}

#[test]
fn socket_without_a_port_is_skipped() {
    assert_eq!(parse("p5\ncx\nf3\nn*:*\nTST=LISTEN\n").unwrap(), []);
}

#[test]
fn unknown_fields_are_ignored() {
    let output = "p5\ncx\nf3\ntIPv4\nPTCP\nn*:80\nTST=LISTEN\n";
    assert_eq!(parse(output).unwrap(), [listener(80, "*", 5, "x")]);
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
