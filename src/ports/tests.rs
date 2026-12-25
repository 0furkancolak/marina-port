use super::*;

#[test]
fn lists_and_ranges_can_be_mixed() {
    let ports = Ports::parse("80,443,3000-3002").unwrap();
    for port in [80, 443, 3000, 3001, 3002] {
        assert!(ports.contains(port), "{port}");
    }
    for port in [79, 81, 2999, 3003] {
        assert!(!ports.contains(port), "{port}");
    }
    assert_eq!(ports.to_string(), "80,443,3000-3002");
}

#[test]
fn single_port_is_recognised() {
    assert_eq!(Ports::parse("80").unwrap().as_single(), Some(80));
    assert_eq!(Ports::parse("80-80").unwrap().as_single(), Some(80));
    assert_eq!(Ports::parse("80-81").unwrap().as_single(), None);
    assert_eq!(Ports::parse("80,81").unwrap().as_single(), None);
}

#[test]
fn malformed_ports_are_rejected() {
    for text in ["", ",", "80,", "0", "65536", "80-", "-80", "90-80", "1-2-3", "a", "80 ,81", "0-5"] {
        assert!(Ports::parse(text).is_err(), "{text:?}");
    }
    assert!(Ports::parse(&vec!["80"; MAX_ITEMS + 1].join(",")).is_err());
}
