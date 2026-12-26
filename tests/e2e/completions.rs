use std::process::Command;

use crate::support::{marina_port, stderr, stdout};

/// The `bash` that Windows finds first may belong to its Linux subsystem. The `sh` of Git is a bash.
const BASH: &str = if cfg!(windows) { "sh" } else { "bash" };

/// What bash offers after `words`, whose last one is still being typed.
fn completions_in_bash(words: &[&str]) -> Vec<String> {
    let script = r#"
        # The bash 3.2 of macOS cannot read `source <(...)`.
        eval "$("$1" completions bash)" || exit
        shift
        COMP_WORDS=("$@")
        COMP_CWORD=$(($# - 1))
        _marina_port
        printf '%s\n' "${COMPREPLY[@]}"
    "#;
    let program = env!("CARGO_BIN_EXE_marina-port");
    let output = Command::new(BASH).args(["-c", script, "bash", program]).args(words).output().unwrap();
    assert!(output.status.success() && output.stderr.is_empty(), "{}", stderr(&output));
    stdout(&output).split_whitespace().map(str::to_owned).collect()
}

#[test]
fn bash_completes_commands_options_and_values() {
    for (words, expected) in [
        (&["marina-port", "wa"][..], &["watch", "wait"][..]),
        (&["marina-port", "--w"], &["--wide"]),
        (&["marina-port", "kill", "3000", "--"], &["--udp", "--force", "--yes"]),
        (&["marina-port", "--wide", "--g"], &["--group"]),
        (&["marina-port", "3000", "--n"], &["--notes"]),
        (&["marina-port", "wait", "3000", "--until", ""], &["open", "free"]),
        (&["marina-port", "completions", "z"], &["zsh"]),
        (&["marina-port", "watch", "--interval", ""], &[]),
        (&["marina-port", "open", "--"], &[]),
    ] {
        assert_eq!(completions_in_bash(words), expected, "{words:?}");
    }
}

#[test]
fn completions_need_a_known_shell() {
    for args in [&["completions"][..], &["completions", "tcsh"], &["completions", "bash", "zsh"]] {
        let output = marina_port(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(stderr(&output).contains("bash, zsh or fish"), "{}", stderr(&output));
    }
}
