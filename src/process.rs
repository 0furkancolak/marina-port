//! Runs a helper program with a deadline and an output limit, and never leaves it behind.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::Error;

#[cfg(test)]
mod tests;

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// How long to wait for the pipes to close once the program itself has ended.
const PIPE_GRACE: Duration = Duration::from_secs(1);

pub struct Limits {
    pub timeout: Duration,
    pub max_output_bytes: usize,
}

#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn run(command: &mut Command, limits: &Limits, stop: &AtomicBool) -> Result<Output, Error> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| Error::CannotStart { program: program.clone(), source })?;
    let stdout = read_in_background(child.stdout.take(), limits.max_output_bytes);
    let stderr = read_in_background(child.stderr.take(), limits.max_output_bytes);

    let waited = wait_for_exit(&mut child, &program, limits.timeout, stop);
    if waited.is_err() {
        // Both calls fail only if the child has already been reaped, which is the goal.
        let _ = child.kill();
        let _ = child.wait();
    }
    let status = waited?;

    let timed_out = || Error::TimedOut { program: program.clone(), after: limits.timeout };
    let stdout = stdout.recv_timeout(PIPE_GRACE).map_err(|_| timed_out())??;
    let stderr = stderr.recv_timeout(PIPE_GRACE).map_err(|_| timed_out())??;
    if stdout.len().max(stderr.len()) > limits.max_output_bytes {
        return Err(Error::OutputTooLarge { program });
    }
    Ok(Output { status, stdout, stderr })
}

/// Reads one byte past the limit so the caller can tell "full" from "too much".
fn read_in_background(
    pipe: Option<impl Read + Send + 'static>,
    max_bytes: usize,
) -> Receiver<io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = match pipe {
            Some(pipe) => pipe.take(max_bytes as u64 + 1).read_to_end(&mut bytes),
            None => Ok(0),
        };
        // The receiver is gone when the program was stopped early.
        let _ = sender.send(result.map(|_| bytes));
    });
    receiver
}

fn wait_for_exit(
    child: &mut Child,
    program: &str,
    timeout: Duration,
    stop: &AtomicBool,
) -> Result<ExitStatus, Error> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if stop.load(Ordering::Relaxed) {
            return Err(Error::Interrupted);
        }
        if started.elapsed() >= timeout {
            return Err(Error::TimedOut { program: program.to_owned(), after: timeout });
        }
        thread::sleep(POLL_INTERVAL);
    }
}
