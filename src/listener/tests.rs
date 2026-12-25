use super::*;

fn listener(address: &str) -> Listener {
    Listener {
        port: 3000,
        address: address.to_owned(),
        owner: Owner { pid: Pid::from_raw(7), command: "Node Server".to_owned() },
        user: None,
        directory: None,
    }
}

#[test]
fn only_loopback_addresses_are_not_exposed() {
    for address in ["127.0.0.1", "127.8.8.8", "[::1]", "[::ffff:127.0.0.1]"] {
        assert!(!listener(address).is_exposed(), "{address}");
    }
    for address in ["*", "0.0.0.0", "[::]", "192.168.1.5", "[fe80::1%en0]", "[fe80::1]"] {
        assert!(listener(address).is_exposed(), "{address}");
    }
}

#[test]
fn query_parts_must_all_match() {
    let query = |ports: &str, process: &str| Query {
        ports: Some(Ports::parse(ports).unwrap()),
        process: Some(process.to_owned()),
        ..Query::all(Protocol::Tcp)
    };
    assert!(query("2999-3001", "node").accepts(&listener("*")));
    assert!(!query("80", "node").accepts(&listener("*")));
    assert!(!query("3000", "python").accepts(&listener("*")));

    let exposed = Query { exposure: Exposure::ExposedOnly, ..Query::all(Protocol::Tcp) };
    assert!(exposed.accepts(&listener("*")) && !exposed.accepts(&listener("[::1]")));
}
