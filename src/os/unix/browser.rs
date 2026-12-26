use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::Error;
use crate::platform::BROWSER_OPENER;

const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Without a desktop `xdg-open` turns into the browser itself and only ends together with it.
const LAUNCH_TIME: Duration = Duration::from_secs(3);

pub fn open_in_browser(url: &str) -> Result<(), Error> {
    let mut child = Command::new(BROWSER_OPENER)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| Error::CannotStart { program: BROWSER_OPENER.to_owned(), source })?;
    match wait_for_launch(&mut child)? {
        Some(status) if !status.success() => Err(Error::BrowserFailed(url.to_owned())),
        _ => Ok(()),
    }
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
