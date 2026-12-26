use super::*;

fn listener() -> Listener {
    Listener {
        port: 5432,
        address: "*".to_owned(),
        owner: Owner { pid: Pid::from_raw(20), command: "postgres".to_owned() },
        user: Some("me".to_owned()),
        directory: None,
    }
}

fn facts(parent: i32, command: &str) -> Facts {
    Facts {
        parent: Some(Pid::from_raw(parent)),
        uptime: Some(Duration::from_secs(3700)),
        memory_kib: 2048,
        command: command.to_owned(),
    }
}

#[test]
fn text_shows_every_fact() {
    let facts =
        HashMap::from([(Pid::from_raw(20), facts(10, "postgres")), (Pid::from_raw(10), facts(1, "zsh"))]);
    let mut out = Vec::new();
    print_text(&mut out, &[describe(listener(), Protocol::Tcp, &facts)]).unwrap();
    let expected = "\
Port         TCP 5432 (usually postgres)
Address      * (exposed to the network)
Process      postgres (PID 20)
User         me
Directory    -
Running for  1 h 1 min
Memory       2.0 MiB
Parent       zsh (PID 10)
";
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}

#[test]
fn process_that_ended_has_unknown_facts() {
    let details = describe(listener(), Protocol::Tcp, &HashMap::new());
    let mut out = Vec::new();
    print_json(&mut out, &[details]).unwrap();
    let json = String::from_utf8(out).unwrap();
    let expected = r#""uptime_seconds":null,"memory_kib":null,"parent_pid":null,"parent":null}]"#;
    assert!(json.trim_end().ends_with(expected), "{json}");
}
