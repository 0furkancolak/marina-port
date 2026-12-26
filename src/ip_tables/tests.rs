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
    assert!(unsafe { rows::<u64>(&[]) }.is_empty());
    assert_eq!(unsafe { rows::<u64>(&[2, 10, 20, 30]) }, [10, 20]);
    assert_eq!(unsafe { rows::<u64>(&[9, 10, 20]) }, [10, 20]);
    // The gap after the number may hold anything.
    const GAP: u64 = 7 << 32;
    assert_eq!(unsafe { rows::<u64>(&[GAP | 1, 10, 20]) }, [10]);
}

const SOCKET_OPENED: SystemTicks = 1_000_000_000;

fn command_of_owner(opened: SystemTicks, started: Option<SystemTicks>) -> String {
    let local = (IpAddr::V4(Ipv4Addr::LOCALHOST), 3000);
    let socket = Socket { pid: Pid::from_raw(42), opened, local, remote: None, state: None };
    owner(&socket, Some(&Holder { name: "node".to_owned(), started })).command
}

#[test]
fn process_younger_than_the_socket_is_not_its_owner() {
    let long_after = SOCKET_OPENED + 1_000 * os::TICKS_PER_MILLISECOND;
    assert_eq!(command_of_owner(SOCKET_OPENED, Some(long_after)), ENDED_PROCESS);
    // Windows did not tell when the socket was opened.
    assert_eq!(command_of_owner(0, Some(SOCKET_OPENED)), ENDED_PROCESS);
}

#[test]
fn older_process_owns_the_socket() {
    let just_after = SOCKET_OPENED + os::TICKS_PER_MILLISECOND;
    for started in [Some(1), Some(SOCKET_OPENED), Some(just_after), None] {
        assert_eq!(command_of_owner(SOCKET_OPENED, started), "node", "{started:?}");
    }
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
    let sockets = unsafe { read_table(ask, |row: &MIB_UDPROW_OWNER_MODULE| udp_socket(row)) };
    assert!(sockets.unwrap().is_empty());
    let endless = |_: *mut c_void, size: &mut u32| {
        *size += 1;
        ERROR_INSUFFICIENT_BUFFER
    };
    // SAFETY: the table is never filled.
    assert!(unsafe { read_table(endless, |row: &MIB_UDPROW_OWNER_MODULE| udp_socket(row)) }.is_err());
}

#[test]
fn unknown_state_is_shown_as_its_number() {
    assert_eq!(state_name(5), "ESTABLISHED");
    assert_eq!(state_name(99), "99");
}

#[test]
fn process_with_two_sockets_is_recognized() {
    let own_sockets = [(); 2].map(|()| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    let ports = own_sockets.map(|socket| (socket.local_addr().unwrap().port(), socket));
    let listeners = listeners(Protocol::Tcp, &AtomicBool::new(false)).unwrap();
    for (port, _socket) in &ports {
        let listener = listeners.iter().find(|listener| listener.port == *port).unwrap();
        assert_eq!(listener.owner.pid, os::getpid());
        assert!(!listener.owner.has_ended(), "{listener:?}");
        assert!(listener.user.is_some(), "{listener:?}");
    }
}
