use std::path::PathBuf;
use std::{env, fs, process};

use nix::errno::Errno;
use nix::sys::signal;
use nix::unistd::Pid;

use super::*;

const LIMITS: Limits = Limits { timeout: Duration::from_secs(10), max_output_bytes: 1024 };

fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

/// A command that records its PID and then hangs without spawning anything.
fn hanging_command(name: &str) -> (Command, PathBuf) {
    let pid_file = env::temp_dir().join(format!("marina-port-{}-{name}", process::id()));
    let mut command = shell("echo $$ > \"$PID_FILE\"; exec sleep 60");
    command.env("PID_FILE", &pid_file);
    (command, pid_file)
}

fn assert_recorded_process_is_gone(pid_file: &PathBuf) {
    let pid = fs::read_to_string(pid_file).unwrap().trim().parse().unwrap();
    fs::remove_file(pid_file).unwrap();
    assert_eq!(signal::kill(Pid::from_raw(pid), None), Err(Errno::ESRCH));
}

#[test]
fn captures_both_streams_and_the_status() {
    let output = run(&mut shell("echo out; echo err >&2; exit 3"), &LIMITS, &AtomicBool::new(false)).unwrap();
    assert_eq!(output.stdout, b"out\n");
    assert_eq!(output.stderr, b"err\n");
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn missing_program_is_reported() {
    let result = run(&mut Command::new("/nonexistent/lsof"), &LIMITS, &AtomicBool::new(false));
    assert!(matches!(result, Err(Error::CannotStart { .. })));
}

#[test]
fn timeout_leaves_no_process_behind() {
    let (mut command, pid_file) = hanging_command("timeout");
    let limits = Limits { timeout: Duration::from_millis(500), ..LIMITS };
    let result = run(&mut command, &limits, &AtomicBool::new(false));
    assert!(matches!(result, Err(Error::TimedOut { .. })));
    assert_recorded_process_is_gone(&pid_file);
}

#[test]
fn stop_request_leaves_no_process_behind() {
    let (mut command, pid_file) = hanging_command("stop");
    let stop = AtomicBool::new(false);
    let result = thread::scope(|scope| {
        scope.spawn(|| {
            while fs::read_to_string(&pid_file).unwrap_or_default().is_empty() {
                thread::sleep(POLL_INTERVAL);
            }
            stop.store(true, Ordering::Relaxed);
        });
        run(&mut command, &LIMITS, &stop)
    });
    assert!(matches!(result, Err(Error::Interrupted)));
    assert_recorded_process_is_gone(&pid_file);
}

#[test]
fn endless_output_is_cut_off() {
    let result = run(&mut shell("exec yes"), &LIMITS, &AtomicBool::new(false));
    assert!(matches!(result, Err(Error::OutputTooLarge { .. })));
}
