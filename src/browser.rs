use crate::availability::{self, PortState};
use crate::error::Error;
use crate::listener::{Endpoint, Protocol};
use crate::os;
use crate::ports::Ports;

#[cfg(test)]
mod tests;

const HTTPS_PORTS: [u16; 2] = [443, 8443];

/// Returns the address that was opened.
pub fn open(port: u16) -> Result<String, Error> {
    let protocol = Protocol::Tcp;
    if availability::state(Endpoint { protocol, port })? == PortState::Free {
        return Err(Error::NoListener { protocol, ports: Ports::single(port) });
    }
    let url = local_url(port);
    os::open_in_browser(&url)?;
    Ok(url)
}

fn local_url(port: u16) -> String {
    let scheme = if HTTPS_PORTS.contains(&port) { "https" } else { "http" };
    format!("{scheme}://localhost:{port}/")
}
