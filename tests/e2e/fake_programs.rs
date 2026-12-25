//! Situations that the real programs cannot be made to produce on demand. Linux only, because the
//! macOS build does not look for programs in `PATH`.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use nix::errno::Errno;
use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;

use crate::support::{ListenerProcess, marina_port, stderr};
use crate::watch::WatchSession;

struct FakeProgram {
    directory: PathBuf,
}

impl FakeProgram {
    fn new(program: &str, name: &str, script: &str) -> Self {
        let directory = env::temp_dir().join(format!("marina-port-{}-{name}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("source");
        fs::write(&source, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&source, fs::Permissions::from_mode(0o755)).unwrap();
        // Writing the program here could fail with "text file busy": a process that another test
        // starts at the same moment briefly inherits the open file. `cp` keeps it to itself.
        let copied = Command::new("cp").arg(&source).arg(directory.join(program)).status().unwrap();
        assert!(copied.success());
        FakeProgram { directory }
    }

    fn command(&self, args: &[&str]) -> Command {
        let path = format!("{}:{}", self.directory.display(), env::var("PATH").unwrap());
        let mut command = marina_port(args);
        command.env("PATH", path).current_dir(&self.directory);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
}

impl Drop for FakeProgram {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fake_lsof(name: &str, script: &str) -> FakeProgram {
    FakeProgram::new("lsof", name, script)
}

fn record(pid: u32, command: &str) -> String {
    format!("p{pid}\\nc{command}\\nf3\\nn*:4000\\nTST=LISTEN\\n")
}

/// Prints `first` on the first call and `later` on every other one.
fn changing_lsof(name: &str, first: &str, later: &str) -> FakeProgram {
    let script = format!("if [ -e called ]; then printf '{later}'; else touch called; printf '{first}'; fi");
    fake_lsof(name, &script)
}

fn assert_kill_spares(listener: &mut ListenerProcess, lsof: &FakeProgram) {
    let output = lsof.run(&["kill", "4000", "--yes"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("changed in the meantime, no signal was sent"), "{}", stderr(&output));
    assert!(listener.is_running());
}

#[test]
fn process_that_released_the_port_is_not_signalled() {
    let mut listener = ListenerProcess::start();
    let lsof = changing_lsof("released", &record(listener.pid(), "node"), "");
    assert_kill_spares(&mut listener, &lsof);
}

#[test]
fn reused_pid_is_not_signalled() {
    let mut listener = ListenerProcess::start();
    let lsof = changing_lsof("reused", &record(listener.pid(), "node"), &record(listener.pid(), "postgres"));
    assert_kill_spares(&mut listener, &lsof);
}

#[test]
fn closed_output_after_the_first_signal_does_not_spare_the_rest() {
    let (mut first, mut second) = (ListenerProcess::start(), ListenerProcess::start());
    let both = record(first.pid(), "node") + &record(second.pid(), "node");
    // Calls: list the owners, re-check the first, re-check the second, see the port free. The third
    // waits until the test has closed the output.
    let script = format!(
        "echo >> calls
        case $(wc -l < calls) in
            1|2) printf '{both}';;
            3) while [ ! -e closed ]; do sleep 0.05; done; printf '{both}';;
        esac"
    );
    let lsof = fake_lsof("closed-output", &script);
    let mut child = lsof.command(&["kill", "4000", "--yes"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map(Result::unwrap);
    assert!(lines.any(|line| line.starts_with("Sent SIGTERM")));
    drop(lines);
    fs::write(lsof.directory.join("closed"), "").unwrap();

    assert!(child.wait().unwrap().success());
    assert_eq!(first.wait_for_signal(), Some(Signal::SIGTERM as i32));
    assert_eq!(second.wait_for_signal(), Some(Signal::SIGTERM as i32));
}

#[test]
fn process_that_took_over_the_port_never_gets_sigkill() {
    let (mut asked, mut successor) = (ListenerProcess::start(), ListenerProcess::start());
    // Calls: list the owner, re-check it, then the successor holds the port.
    let script = format!(
        "echo >> calls
        case $(wc -l < calls) in
            1|2) printf '{}';;
            *) printf '{}';;
        esac",
        record(asked.pid(), "node"),
        record(successor.pid(), "node")
    );
    let output = fake_lsof("successor", &script).run(&["kill", "4000", "--force", "--yes"]);
    assert_eq!(output.status.code(), Some(1));
    let expected = format!("port 4000 is still held by node (PID {})", successor.pid());
    assert!(stderr(&output).contains(&expected), "{}", stderr(&output));
    assert_eq!(asked.wait_for_signal(), Some(Signal::SIGTERM as i32));
    assert!(successor.is_running());
}

#[test]
fn watch_spares_a_process_that_released_the_port_before_the_yes() {
    let (mut shown, mut successor) = (ListenerProcess::start(), ListenerProcess::start());
    let script = format!(
        "if [ -e changed ]; then printf '{}'; else printf '{}'; fi",
        record(successor.pid(), "node"),
        record(shown.pid(), "node")
    );
    let lsof = fake_lsof("watch-changed", &script);
    let mut session = WatchSession::start(&mut lsof.command(&["watch", "--interval", "1"]));
    session.wait_for_text(&shown.pid().to_string());
    session.press("\x1b[B");
    session.press("x");
    session.wait_for_text(&format!("Send SIGTERM to node (PID {})", shown.pid()));

    // The list moves on to the successor, but the question stays about the process it named.
    fs::write(lsof.directory.join("changed"), "").unwrap();
    session.wait_until("the successor in the list", |screen| {
        screen.contains(&format!("4000  {}", successor.pid()))
    });
    session.press("y");
    session.wait_for_text("changed in the meantime, no signal was sent");
    assert!(shown.is_running());
    assert!(successor.is_running());
}

#[test]
fn malformed_output_is_reported() {
    let output = fake_lsof("malformed", "echo pabc").run(&["list"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("unexpected lsof output: invalid PID \"abc\""), "{}", stderr(&output));
}

#[test]
fn failure_is_reported_with_its_message() {
    let output = fake_lsof("failure", "echo 'illegal option' >&2; exit 1").run(&["list"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("lsof failed: illegal option"), "{}", stderr(&output));
}

#[test]
fn output_cut_short_by_a_signal_is_not_trusted() {
    let script = format!("printf '{}'; kill -KILL $$", record(1234, "node"));
    let output = fake_lsof("killed", &script).run(&["list"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("lsof failed: signal: 9"), "{}", stderr(&output));
}

#[test]
fn hanging_lsof_times_out() {
    let output = fake_lsof("hanging", "exec sleep 60").run(&["list"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("did not finish within 5 seconds"), "{}", stderr(&output));
}

#[test]
fn quitting_watch_ends_a_hanging_lsof() {
    let lsof = fake_lsof("watch", "echo $$ > pid.new; mv pid.new pid; exec sleep 60");
    let mut session = WatchSession::start(&mut lsof.command(&["watch"]));
    session.wait_for_text("scanning");
    let pid = wait_for_file(&lsof.directory.join("pid")).trim().parse().unwrap();

    session.press("q");
    assert!(session.wait_for_exit().success());
    assert_eq!(signal::kill(Pid::from_raw(pid), None), Err(Errno::ESRCH));
}

fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(content) = fs::read_to_string(path) {
            return content;
        }
        assert!(Instant::now() < deadline, "{} was never written", path.display());
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn missing_lsof_is_reported() {
    let lsof = fake_lsof("missing", "");
    let output = lsof.command(&["list"]).env("PATH", "/nonexistent").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("cannot run lsof"), "{}", stderr(&output));
}

#[test]
fn open_hands_the_address_to_the_browser() {
    let listener = ListenerProcess::start();
    let browser = FakeProgram::new("xdg-open", "browser", "echo \"$@\" > opened");
    let output = browser.run(&["open", &listener.port.to_string()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let opened = fs::read_to_string(browser.directory.join("opened")).unwrap();
    assert_eq!(opened, format!("http://localhost:{}/\n", listener.port));
}

#[test]
fn open_reports_a_browser_that_fails() {
    let listener = ListenerProcess::start();
    let output =
        FakeProgram::new("xdg-open", "no-browser", "exit 3").run(&["open", &listener.port.to_string()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("could not open"), "{}", stderr(&output));
}

#[test]
fn open_needs_a_listener() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let browser = FakeProgram::new("xdg-open", "unused-browser", "touch opened");
    let output = browser.run(&["open", &port.to_string()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!browser.directory.join("opened").exists());
}
