use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use nix::pty::{Winsize, openpty};
use nix::sys::signal::{self, Signal};
use nix::sys::termios::{LocalFlags, tcgetattr};
use nix::unistd::Pid;

use crate::support::{ListenerProcess, marina_port, stderr};

const WINDOW: Winsize = Winsize { ws_row: 24, ws_col: 100, ws_xpixel: 0, ws_ypixel: 0 };
const TIMEOUT: Duration = Duration::from_secs(20);

/// `marina-port watch` running in a terminal of its own.
pub struct WatchSession {
    child: Child,
    keyboard: File,
    screen: Receiver<Vec<u8>>,
    terminal: OwnedFd,
}

impl WatchSession {
    pub fn start(command: &mut Command) -> Self {
        let pty = openpty(&WINDOW, None).unwrap();
        let child = command
            .env("TERM", "xterm-256color")
            .stdin(Stdio::from(pty.slave.try_clone().unwrap()))
            .stdout(Stdio::from(pty.slave.try_clone().unwrap()))
            .stderr(Stdio::from(pty.slave.try_clone().unwrap()))
            .spawn()
            .unwrap();
        let screen = read_in_background(File::from(pty.master.try_clone().unwrap()));
        WatchSession { child, keyboard: File::from(pty.master), screen, terminal: pty.slave }
    }

    pub fn wait_for_text(&self, expected: &str) {
        let deadline = Instant::now() + TIMEOUT;
        let mut seen = Vec::new();
        while !String::from_utf8_lossy(&seen).contains(expected) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.screen.recv_timeout(remaining) {
                Ok(bytes) => seen.extend(bytes),
                Err(_) => panic!("{expected:?} never appeared in {:?}", String::from_utf8_lossy(&seen)),
            }
        }
    }

    pub fn press(&mut self, key: &str) {
        self.keyboard.write_all(key.as_bytes()).unwrap();
    }

    pub fn wait_for_exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "watch did not end");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Raw mode turns echo off, so echo tells whether the terminal was given back.
    fn echoes_input(&self) -> bool {
        tcgetattr(&self.terminal).unwrap().local_flags.contains(LocalFlags::ECHO)
    }
}

impl Drop for WatchSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read_in_background(mut master: File) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(length @ 1..) = master.read(&mut buffer) {
            if sender.send(buffer[..length].to_vec()).is_err() {
                return;
            }
        }
    });
    receiver
}

#[test]
fn refreshes_when_the_port_closes_and_quits_on_q() {
    let listener = ListenerProcess::start();
    let port = listener.port.to_string();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &port, "--interval", "1"]));
    session.wait_for_text(&listener.pid().to_string());
    assert!(!session.echoes_input());

    drop(listener);
    session.wait_for_text("visible");

    session.press("q");
    assert!(session.wait_for_exit().success());
    assert!(session.echoes_input());
}

#[test]
fn sigterm_restores_the_terminal() {
    let mut session = WatchSession::start(&mut marina_port(&["watch"]));
    session.wait_for_text("updated");
    assert!(!session.echoes_input());

    signal::kill(Pid::from_raw(session.child.id() as i32), Signal::SIGTERM).unwrap();
    assert!(session.wait_for_exit().success());
    assert!(session.echoes_input());
}

#[test]
fn needs_a_terminal() {
    let output = marina_port(&["watch"]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("needs a terminal"), "{}", stderr(&output));
}
