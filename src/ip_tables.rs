//! Asks Windows for its tables of sockets, which name the process behind each one.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NOT_SUPPORTED, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_MODULE, MIB_TCPROW_OWNER_MODULE,
    MIB_UDP6ROW_OWNER_MODULE, MIB_UDPROW_OWNER_MODULE, TCP_TABLE_OWNER_MODULE_ALL, UDP_TABLE_OWNER_MODULE,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

use crate::connections::{Connection, Peer};
use crate::error::Error;
use crate::listener::{ENDED_PROCESS, Listener, Owner, Protocol, distinct_owners};
use crate::os::{self, Pid, SystemTicks};
use crate::process_tree::windows as processes;
use crate::sockets::{put_connections_in_order, put_listeners_in_order};

#[cfg(test)]
mod tests;

/// The states by the numbers of `MIB_TCP_STATE`, with the names that `lsof` uses.
const TCP_STATES: [(u32, &str); 12] = [
    (1, "CLOSED"),
    (LISTEN, "LISTEN"),
    (3, "SYN_SENT"),
    (4, "SYN_RCVD"),
    (5, "ESTABLISHED"),
    (6, "FIN_WAIT_1"),
    (7, "FIN_WAIT_2"),
    (8, "CLOSE_WAIT"),
    (9, "CLOSING"),
    (10, "LAST_ACK"),
    (11, "TIME_WAIT"),
    (12, "CLOSED"),
];
const LISTEN: u32 = 2;

/// Windows gives the sockets that belong to no process any more to this one.
const IDLE_PROCESS: Pid = Pid::from_raw(0);
/// The times of processes and sockets may come from clocks of different precision.
const CLOCK_TOLERANCE: SystemTicks = 20 * os::TICKS_PER_MILLISECOND;

/// New sockets may appear between the question for the size and the one for the table.
const MAX_ATTEMPTS: usize = 10;
const SPARE_BYTES: u32 = 4096;

/// The process that has a PID now.
struct Holder {
    name: String,
    /// `None` if this program may not look.
    started: Option<SystemTicks>,
}

/// One row of any of the four tables.
struct Socket {
    /// The process that opened it. It may have ended since, and another one may have this PID now.
    pid: Pid,
    opened: SystemTicks,
    local: (IpAddr, u16),
    /// Only TCP has these two.
    remote: Option<(IpAddr, u16)>,
    state: Option<u32>,
}

pub fn listeners(protocol: Protocol, stop: &AtomicBool) -> Result<Vec<Listener>, Error> {
    check_stop(stop)?;
    let is_open = |socket: &Socket| socket.state.is_none_or(|state| state == LISTEN) && socket.local.1 != 0;
    let sockets: Vec<_> = sockets_of(protocol)?.into_iter().filter(is_open).collect();
    let holders = holders_of(&sockets);
    let mut users = HashMap::new();
    let to_listener = |socket: Socket| {
        let owner = owner(&socket, holders.get(&socket.pid));
        let user = users.entry(socket.pid).or_insert_with(|| os::user_of(socket.pid));
        Listener {
            port: socket.local.1,
            address: describe(socket.local.0),
            user: user.clone().filter(|_| !owner.has_ended()),
            owner,
            directory: None,
        }
    };
    let mut listeners = sockets.into_iter().map(to_listener).collect();
    put_listeners_in_order(&mut listeners);
    Ok(listeners)
}

pub fn connections(protocol: Protocol) -> Result<Vec<Connection>, Error> {
    if protocol == Protocol::Udp {
        return Err(Error::NoUdpConnections);
    }
    let is_connection = |socket: &Socket| socket.state != Some(LISTEN) && socket.pid != IDLE_PROCESS;
    let sockets: Vec<_> = sockets_of(protocol)?.into_iter().filter(is_connection).collect();
    let holders = holders_of(&sockets);
    let to_connection = |socket: &Socket| {
        let remote = peer(socket.remote?)?;
        let state = socket.state.map(state_name);
        let owner = owner(socket, holders.get(&socket.pid));
        Some(Connection { local: peer(socket.local)?, remote, state, owner })
    };
    let mut connections = sockets.iter().filter_map(to_connection).collect();
    put_connections_in_order(&mut connections);
    Ok(connections)
}

/// Fills in the working directories. Those that this program may not read stay unknown.
pub fn add_directories(listeners: &mut [Listener], stop: &AtomicBool) -> Result<(), Error> {
    check_stop(stop)?;
    let pids: Vec<_> = distinct_owners(listeners).iter().map(|owner| owner.pid).collect();
    let directories = processes::directories(&pids);
    for listener in listeners.iter_mut().filter(|listener| !listener.owner.has_ended()) {
        listener.directory = directories.get(&listener.owner.pid).cloned();
    }
    Ok(())
}

fn check_stop(stop: &AtomicBool) -> Result<(), Error> {
    if stop.load(Ordering::Relaxed) { Err(Error::Interrupted) } else { Ok(()) }
}

fn holders_of(sockets: &[Socket]) -> HashMap<Pid, Holder> {
    // Without duplicates, because `sysinfo` forgets a process that it is asked for twice.
    let pids: HashSet<_> = sockets.iter().map(|socket| socket.pid).collect();
    let to_holder = |(pid, name)| (pid, Holder { name, started: os::start_of(pid) });
    processes::names(&pids.into_iter().collect::<Vec<_>>()).into_iter().map(to_holder).collect()
}

/// A socket outlives its process if another process has inherited it. Windows may then give the PID
/// to a new process, which has nothing to do with the socket.
fn owner(socket: &Socket, holder: Option<&Holder>) -> Owner {
    let command = holder.filter(|holder| may_have_opened(holder, socket));
    let command = command.map_or(ENDED_PROCESS, |holder| &holder.name).to_owned();
    Owner { pid: socket.pid, command }
}

/// A socket without a time counts as older than every process, so that no wrong process is ended.
fn may_have_opened(holder: &Holder, socket: &Socket) -> bool {
    holder.started.is_none_or(|started| started <= socket.opened.saturating_add(CLOCK_TOLERANCE))
}

/// An end without a port is not connected.
fn peer((address, port): (IpAddr, u16)) -> Option<Peer> {
    (port != 0).then(|| Peer { port, address: describe(address) })
}

/// Writes addresses as `lsof` does.
fn describe(address: IpAddr) -> String {
    match address {
        address if address.is_unspecified() => "*".to_owned(),
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => format!("[{address}]"),
    }
}

fn state_name(state: u32) -> String {
    let known = TCP_STATES.iter().find(|(number, _)| *number == state);
    known.map_or_else(|| state.to_string(), |(_, name)| (*name).to_owned())
}

fn sockets_of(protocol: Protocol) -> Result<Vec<Socket>, Error> {
    let (ipv4, ipv6) = (u32::from(AF_INET), u32::from(AF_INET6));
    // SAFETY: `read_table` passes a buffer together with its size, and every type of row is the one
    // that belongs to the table and the address family that are asked for.
    unsafe {
        Ok(match protocol {
            Protocol::Tcp => {
                let read = |family| {
                    move |table, size: &mut u32| {
                        GetExtendedTcpTable(table, size, 0, family, TCP_TABLE_OWNER_MODULE_ALL, 0)
                    }
                };
                let mut sockets = read_table(read(ipv4), |row: &MIB_TCPROW_OWNER_MODULE| tcp_socket(row))?;
                sockets.extend(read_table(read(ipv6), |row: &MIB_TCP6ROW_OWNER_MODULE| tcp6_socket(row))?);
                sockets
            }
            Protocol::Udp => {
                let read = |family| {
                    move |table, size: &mut u32| {
                        GetExtendedUdpTable(table, size, 0, family, UDP_TABLE_OWNER_MODULE, 0)
                    }
                };
                let mut sockets = read_table(read(ipv4), |row: &MIB_UDPROW_OWNER_MODULE| udp_socket(row))?;
                sockets.extend(read_table(read(ipv6), |row: &MIB_UDP6ROW_OWNER_MODULE| udp6_socket(row))?);
                sockets
            }
        })
    }
}

/// `ask` gets a buffer and its size in bytes, which it replaces with the size that it needs.
///
/// # Safety
/// The buffer has to hold a number of rows and then that many `Row`s once `ask` returns `NO_ERROR`.
unsafe fn read_table<Row>(
    ask: impl Fn(*mut c_void, &mut u32) -> u32,
    to_socket: impl Fn(&Row) -> Socket,
) -> Result<Vec<Socket>, Error> {
    // The largest numbers in the rows have 64 bits, so this aligns them.
    let mut table: Vec<u64> = Vec::new();
    let mut size = 0;
    for _ in 0..MAX_ATTEMPTS {
        match ask(table.as_mut_ptr().cast(), &mut size) {
            NO_ERROR => return Ok(unsafe { rows(&table) }.iter().map(to_socket).collect()),
            ERROR_INSUFFICIENT_BUFFER => {
                size = size.saturating_add(SPARE_BYTES);
                table = vec![0; (size as usize).div_ceil(size_of::<u64>())];
            }
            // A machine without IPv6.
            ERROR_NOT_SUPPORTED => return Ok(Vec::new()),
            code => return Err(io::Error::from_raw_os_error(code.cast_signed()).into()),
        }
    }
    Err(io::Error::other("the table of sockets keeps growing").into())
}

/// # Safety
/// The first 32 bits of the table are the number of `Row`s that follow it.
unsafe fn rows<Row>(table: &[u64]) -> &[Row] {
    // The alignment of the rows leaves a gap of 32 bits after the number.
    const { assert!(align_of::<Row>() == align_of::<u64>()) };
    let Some((start, content)) = table.split_first() else { return &[] };
    let [first, second, third, fourth, ..] = start.to_ne_bytes();
    let count = u32::from_ne_bytes([first, second, third, fourth]);
    let room = size_of_val(content) / size_of::<Row>();
    unsafe { std::slice::from_raw_parts(content.as_ptr().cast(), room.min(count as usize)) }
}

fn tcp_socket(row: &MIB_TCPROW_OWNER_MODULE) -> Socket {
    Socket {
        pid: Pid::from_system(row.dwOwningPid),
        opened: row.liCreateTimestamp,
        local: (ipv4(row.dwLocalAddr), port(row.dwLocalPort)),
        remote: Some((ipv4(row.dwRemoteAddr), port(row.dwRemotePort))),
        state: Some(row.dwState),
    }
}

fn tcp6_socket(row: &MIB_TCP6ROW_OWNER_MODULE) -> Socket {
    Socket {
        pid: Pid::from_system(row.dwOwningPid),
        opened: row.liCreateTimestamp,
        local: (ipv6(row.ucLocalAddr), port(row.dwLocalPort)),
        remote: Some((ipv6(row.ucRemoteAddr), port(row.dwRemotePort))),
        state: Some(row.dwState),
    }
}

fn udp_socket(row: &MIB_UDPROW_OWNER_MODULE) -> Socket {
    let local = (ipv4(row.dwLocalAddr), port(row.dwLocalPort));
    Socket {
        pid: Pid::from_system(row.dwOwningPid),
        opened: row.liCreateTimestamp,
        local,
        remote: None,
        state: None,
    }
}

fn udp6_socket(row: &MIB_UDP6ROW_OWNER_MODULE) -> Socket {
    let local = (ipv6(row.ucLocalAddr), port(row.dwLocalPort));
    Socket {
        pid: Pid::from_system(row.dwOwningPid),
        opened: row.liCreateTimestamp,
        local,
        remote: None,
        state: None,
    }
}

/// The bytes are in the order of the network, whatever the type says.
fn ipv4(address: u32) -> IpAddr {
    Ipv4Addr::from(address.to_ne_bytes()).into()
}

fn ipv6(address: [u8; 16]) -> IpAddr {
    Ipv6Addr::from(address).into()
}

/// Only the lower half is used, and in the order of the network.
fn port(field: u32) -> u16 {
    let [first, second, ..] = field.to_ne_bytes();
    u16::from_be_bytes([first, second])
}
