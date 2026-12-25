use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::availability::{self, PortState};
use crate::error::Error;
use crate::listener::{Endpoint, Protocol};
use crate::platform::BROWSER_OPENER;
use crate::ports::Ports;

#[cfg(test)]
mod tests;

const HTTPS_PORTS: [u16; 2] = [443, 8443];
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Without a desktop `xdg-open` turns into the browser itself and only ends together with it.
const LAUNCH_TIME: Duration = Duration::from_secs(3);

/// Returns the address that was opened.
pub fn open(port: u16) -> Result<String, Error> {
    let protocol = Protocol::Tcp;
    if availability::state(Endpoint { protocol, port })? == PortState::Free {
        return Err(Error::NoListener { protocol, ports: Ports::single(port) });
    }
    let url = local_url(port);
    let mut child = Command::new(BROWSER_OPENER)
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| Error::CannotStart { program: BROWSER_OPENER.to_owned(), source })?;
    match wait_for_launch(&mut child)? {
        Some(status) if !status.success() => Err(Error::BrowserFailed(url)),
        _ => Ok(url),
    }
}

fn local_url(port: u16) -> String {
    let scheme = if HTTPS_PORTS.contains(&port) { "https" } else { "http" };
    format!("{scheme}://localhost:{port}/")
}

/// `None` means that it is still running, which is fine for a browser. It is left alone.
fn wait_for_launch(child: &mut Child) -> io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    while started.elapsed() < LAUNCH_TIME {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        thread::sleep(POLL_INTERVAL);
    }
    Ok(None)
}
