use super::*;

#[test]
fn numbers_are_read_in_the_order_of_the_network() {
    assert_eq!(port(u32::from_ne_bytes([0x0b, 0xb8, 0, 0])), 3000);
    assert_eq!(ipv4(u32::from_ne_bytes([127, 0, 0, 1])), IpAddr::V4(Ipv4Addr::LOCALHOST));
}

#[test]
fn addresses_look_like_those_of_lsof() {
    for (address, expected) in [("0.0.0.0", "*"), ("::", "*"), ("127.0.0.1", "127.0.0.1"), ("::1", "[::1]")] {
        assert_eq!(describe(address.parse().unwrap()), expected);
    }
}

#[test]
fn rows_never_reach_past_the_table() {
    assert!(unsafe { rows::<u32>(&[]) }.is_empty());
    assert_eq!(unsafe { rows::<u32>(&[2, 10, 20, 30]) }, [10, 20]);
    assert_eq!(unsafe { rows::<u32>(&[9, 10, 20]) }, [10, 20]);
}

#[test]
fn growing_table_is_asked_for_again() {
    let calls = std::cell::Cell::new(0);
    let ask = |table: *mut c_void, size: &mut u32| {
        calls.set(calls.get() + 1);
        if calls.get() < 3 {
            *size = 4;
            return ERROR_INSUFFICIENT_BUFFER;
        }
        // SAFETY: the calls before asked for at least this much room.
        unsafe { table.cast::<u32>().write(0) };
        NO_ERROR
    };
    // SAFETY: the table says that it has no rows.
    let sockets = unsafe { read_table(ask, |row: &MIB_UDPROW_OWNER_PID| udp_socket(row)) };
    assert!(sockets.unwrap().is_empty());
    let endless = |_: *mut c_void, size: &mut u32| {
        *size += 1;
        ERROR_INSUFFICIENT_BUFFER
    };
    // SAFETY: the table is never filled.
    assert!(unsafe { read_table(endless, |row: &MIB_UDPROW_OWNER_PID| udp_socket(row)) }.is_err());
}

#[test]
fn unknown_state_is_shown_as_its_number() {
    assert_eq!(state_name(5), "ESTABLISHED");
    assert_eq!(state_name(99), "99");
}
