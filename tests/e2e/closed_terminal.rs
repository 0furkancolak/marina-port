//! The live screen in a terminal window that goes away. `script` plays the window, and it takes its
//! arguments in another order on Linux.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;

const TIMEOUT: Duration = Duration::from_secs(20);
/// Only a program that already waits for a key can miss that its window goes away.
const UNTIL_IT_WAITS_FOR_KEYS: Duration = Duration::from_secs(2);
const PID_MARK: &str = "watch-pid=";
/// Switches to the alternate screen. The text of the screen is no sign: this window has no size.
const LIVE_SCREEN_STARTS: &str = "\x1b[?1049h";
/// Printed before the live screen, so its process id can be read from the window.
const ANNOUNCE_AND_WATCH: &str =
    concat!("echo watch-pid=$$; exec '", env!("CARGO_BIN_EXE_marina-port"), "' watch");

fn open_window() -> Child {
    let mut window = Command::new("script");
    if cfg!(target_os = "macos") {
        window.args(["-q", "/dev/null", "sh", "-c", ANNOUNCE_AND_WATCH]);
    } else {
        window.args(["-q", "-c", ANNOUNCE_AND_WATCH, "/dev/null"]);
    }
    window.env("TERM", "xterm-256color").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap()
}

/// Waits for the live screen.
fn read_watch_pid(window: &mut Child) -> Pid {
    let output = window.stdout.as_mut().unwrap();
    let mut text = String::new();
    let mut buffer = [0; 4096];
    while !text.contains(LIVE_SCREEN_STARTS) {
        let length = output.read(&mut buffer).unwrap();
        assert!(length > 0, "the window closed too early: {text}");
        text.push_str(&String::from_utf8_lossy(&buffer[..length]));
    }
    let (_, rest) = text.split_once(PID_MARK).unwrap();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Pid::from_raw(digits.parse().unwrap())
}

fn ends_in_time(pid: Pid) -> bool {
    let started = Instant::now();
    while started.elapsed() < TIMEOUT {
        if signal::kill(pid, None).is_err() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn closed_window_ends_the_live_screen() {
    let mut window = open_window();
    let pid = read_watch_pid(&mut window);
    thread::sleep(UNTIL_IT_WAITS_FOR_KEYS);
    window.kill().unwrap();
    window.wait().unwrap();

    let has_ended = ends_in_time(pid);
    if !has_ended {
        // It would keep a processor busy for ever.
        signal::kill(pid, Signal::SIGKILL).unwrap();
    }
    assert!(has_ended, "marina-port still runs without its window");
}
