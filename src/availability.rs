//! Tells whether ports are in use, also when the process behind them is not visible.

use std::collections::BTreeSet;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::Error;
use crate::listener::{Endpoint, Protocol, Query};
use crate::sockets;

const LOOPBACK: [IpAddr; 2] = [IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)];
const CONNECT_TIMEOUT: Duration = Duration::from_millis(200);
const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortState {
    Open,
    Free,
}

impl PortState {
    pub fn name(self) -> &'static str {
        match self {
            PortState::Open => "open",
            PortState::Free => "free",
        }
    }
}

pub fn state(endpoint: Endpoint) -> Result<PortState, Error> {
    let has_visible_listener = !sockets::scan(&endpoint.query())?.is_empty();
    let is_open =
        has_visible_listener || (endpoint.protocol == Protocol::Tcp && accepts_connections(endpoint.port));
    Ok(if is_open { PortState::Open } else { PortState::Free })
}

pub fn wait_until(endpoint: Endpoint, wanted: PortState, timeout: Duration) -> Result<(), Error> {
    let started = Instant::now();
    while state(endpoint)? != wanted {
        if started.elapsed() >= timeout {
            return Err(Error::WaitTimedOut { endpoint, wanted, after: timeout });
        }
        thread::sleep(POLL_INTERVAL);
    }
    Ok(())
}

/// The first TCP port from `first` on that a program of this user could listen on.
pub fn find_free_port(first: u16) -> Result<u16, Error> {
    let listeners = sockets::scan(&Query::all(Protocol::Tcp))?;
    let held: BTreeSet<_> = listeners.iter().map(|listener| listener.port).collect();
    (first..=u16::MAX)
        .find(|port| !held.contains(port) && can_be_bound(*port) && !accepts_connections(*port))
        .ok_or(Error::NoFreePort(first))
}

/// Only tries loopback addresses, so the port is never opened to the network and macOS does not ask
/// about incoming connections.
fn can_be_bound(port: u16) -> bool {
    LOOPBACK.into_iter().all(|address| match TcpListener::bind((address, port)) {
        Ok(_) => true,
        // A machine without IPv6 fails in other ways, which is no reason to call the port taken.
        Err(error) => address.is_ipv6() && !is_refusal(error.kind()),
    })
}

fn is_refusal(error: io::ErrorKind) -> bool {
    matches!(error, io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied)
}

fn accepts_connections(port: u16) -> bool {
    LOOPBACK.into_iter().any(|address| {
        TcpStream::connect_timeout(&SocketAddr::new(address, port), CONNECT_TIMEOUT)
            .is_ok_and(|stream| !is_connected_to_itself(&stream))
    })
}

/// The system may pick the very port that is being tried as the local end of the connection.
fn is_connected_to_itself(stream: &TcpStream) -> bool {
    matches!((stream.local_addr(), stream.peer_addr()), (Ok(local), Ok(peer)) if local == peer)
}
