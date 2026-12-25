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

use crate::screen::Screen;
use crate::support::{ListenerProcess, marina_port, stderr};

const WINDOW: Winsize = Winsize { ws_row: 24, ws_col: 100, ws_xpixel: 0, ws_ypixel: 0 };
const TIMEOUT: Duration = Duration::from_secs(20);

/// `marina-port watch` running in a terminal of its own.
pub struct WatchSession {
    child: Child,
    keyboard: File,
    output: Receiver<Vec<u8>>,
    screen: Screen,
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
        let output = read_in_background(File::from(pty.master.try_clone().unwrap()));
        WatchSession {
            child,
            keyboard: File::from(pty.master),
            output,
            screen: Screen::new(WINDOW.ws_row, WINDOW.ws_col),
            terminal: pty.slave,
        }
    }

    pub fn wait_for_text(&mut self, expected: &str) {
        self.wait_until(&format!("{expected:?} on the screen"), |screen| screen.contains(expected));
    }

    pub fn wait_until(&mut self, goal: &str, is_reached: impl Fn(&str) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !is_reached(&self.screen.text()) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.output.recv_timeout(remaining) {
                Ok(bytes) => self.screen.write(&bytes),
                Err(_) => panic!("waited in vain for {goal}:\n{}", self.screen.text()),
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

/// Part of the name of this test program, which is also the helpers'. Without it the ports of a busy
/// machine would push the helpers off the screen.
const ONLY_HELPERS: [&str; 2] = ["--process", "e2e"];

fn watch_helpers() -> WatchSession {
    WatchSession::start(marina_port(&["watch"]).args(ONLY_HELPERS))
}

const DOWN: &str = "\x1b[B";
const ENTER: &str = "\r";

#[test]
fn selected_process_is_closed_after_a_yes() {
    let mut listener = ListenerProcess::start();
    let port = listener.port.to_string();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &port]));
    session.wait_for_text(&listener.pid().to_string());

    session.press(DOWN);
    session.press("x");
    session.wait_for_text("Send SIGTERM to");
    session.wait_for_text(&format!("(PID {})", listener.pid()));
    assert!(listener.is_running());
    session.press("y");
    session.wait_for_text("released port");
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGTERM as i32));
    session.wait_for_text("No visible process listens");

    session.press("q");
    assert!(session.wait_for_exit().success());
}

#[test]
fn any_other_key_cancels_the_close() {
    let mut listener = ListenerProcess::start();
    let port = listener.port.to_string();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &port]));
    session.wait_for_text(&listener.pid().to_string());
    session.press(DOWN);
    for key in ["n", ENTER, "q", DOWN] {
        session.press("x");
        session.wait_for_text("Send SIGTERM to");
        session.press(key);
        session.wait_for_text("no signal was sent");
    }
    assert!(listener.is_running());
}

#[test]
fn process_that_survives_sigterm_is_reported_on_the_screen() {
    let mut listener = ListenerProcess::start_ignoring_sigterm();
    let port = listener.port.to_string();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &port]));
    session.wait_for_text(&listener.pid().to_string());
    session.press(DOWN);
    session.press("x");
    session.wait_for_text("Send SIGTERM to");
    session.press("y");
    session.wait_for_text("is still held by");
    assert!(listener.is_running());
}

#[test]
fn filter_narrows_the_list_while_typing() {
    let (wanted, other) = (ListenerProcess::start(), ListenerProcess::start());
    let (wanted_port, other_port) = (wanted.port.to_string(), other.port.to_string());
    let mut session = watch_helpers();
    session.wait_until("both ports", |screen| screen.contains(&wanted_port) && screen.contains(&other_port));

    session.press("/");
    session.press(&wanted_port);
    session.wait_until("only the wanted port", |screen| {
        screen.contains(&wanted_port) && !screen.contains(&other_port)
    });
    session.press(ENTER);
    session.press("\x1b");
    session.wait_for_text(&other_port);
}

#[test]
fn survivor_can_be_killed_after_a_separate_yes() {
    let mut listener = ListenerProcess::start_ignoring_sigterm();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &listener.port.to_string()]));
    session.wait_for_text(&listener.pid().to_string());
    session.press(DOWN);
    session.press("X");
    session.wait_for_text("Close it with x first");
    session.press("x");
    session.wait_for_text("Send SIGTERM to");
    session.press("y");
    session.wait_for_text("Press X");
    assert!(listener.is_running());

    session.press("X");
    session.wait_for_text("Send SIGKILL to");
    session.press("n");
    session.wait_for_text("no signal was sent");
    assert!(listener.is_running());
    session.press("X");
    session.wait_for_text("Send SIGKILL to");
    session.press("y");
    session.wait_for_text("released port");
    assert_eq!(listener.wait_for_signal(), Some(Signal::SIGKILL as i32));
}

#[test]
fn closed_port_is_announced() {
    let (gone, staying) = (ListenerProcess::start(), ListenerProcess::start());
    let ports = format!("{},{}", gone.port, staying.port);
    let announcement = format!("closed: {}", gone.port);
    let mut session = WatchSession::start(&mut marina_port(&["watch", &ports, "--interval", "1"]));
    session.wait_for_text(&gone.pid().to_string());
    drop(gone);
    session.wait_for_text(&announcement);
}

#[test]
fn protocol_can_be_switched() {
    let (tcp, udp) = (ListenerProcess::start(), ListenerProcess::start_with_udp());
    let (tcp_pid, udp_pid) = (tcp.pid().to_string(), udp.pid().to_string());
    let mut session = watch_helpers();
    session.wait_for_text(&tcp_pid);
    session.press("u");
    session.wait_until("only UDP", |screen| screen.contains(&udp_pid) && !screen.contains(&tcp_pid));
    session.wait_for_text("listening UDP ports");
    session.press("u");
    session.wait_until("only TCP", |screen| screen.contains(&tcp_pid) && !screen.contains(&udp_pid));
}

#[test]
fn panel_describes_the_selected_process() {
    let listener = ListenerProcess::start();
    let mut session = WatchSession::start(&mut marina_port(&["watch", &listener.port.to_string()]));
    session.wait_for_text(&listener.pid().to_string());
    session.press(DOWN);
    session.press("i");
    session.wait_for_text("Running for");
    session.wait_for_text(&format!("(PID {})", std::process::id()));
    session.press("i");
    session.wait_until("the panel to close", |screen| !screen.contains("Running for"));
}
