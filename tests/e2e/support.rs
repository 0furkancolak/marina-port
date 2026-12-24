use std::env;
use std::io::{self, BufRead, BufReader, PipeWriter, Read, Write};
use std::net::TcpListener;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const BEHAVIOUR: &str = "MARINA_PORT_TEST_LISTENER";
const IGNORES_SIGTERM: &str = "ignores-sigterm";
const DIES_ON_SIGTERM: &str = "dies-on-sigterm";
const PORT_PREFIX: &str = "listening on ";

/// A process of our own that listens on a free port. These are the only processes the tests signal.
pub struct ListenerProcess {
    child: Child,
    pub port: u16,
}

impl ListenerProcess {
    pub fn start() -> Self {
        Self::start_with(DIES_ON_SIGTERM)
    }

    pub fn start_ignoring_sigterm() -> Self {
        Self::start_with(IGNORES_SIGTERM)
    }

    fn start_with(behaviour: &str) -> Self {
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "support::listener_process", "--ignored", "--nocapture"])
            .env(BEHAVIOUR, behaviour)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let port = read_port(&mut child);
        ListenerProcess { child, port }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    pub fn wait_for_signal(&mut self) -> Option<i32> {
        use std::os::unix::process::ExitStatusExt;
        self.child.wait().unwrap().signal()
    }
}

impl Drop for ListenerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read_port(child: &mut Child) -> u16 {
    let lines = BufReader::new(child.stdout.as_mut().unwrap()).lines();
    // The test harness may print its own text on the same line first.
    lines
        .map(Result::unwrap)
        .find_map(|line| line.split_once(PORT_PREFIX).map(|(_, port)| port.parse().unwrap()))
        .expect("the listener did not report its port")
}

#[test]
#[ignore = "helper process that the other tests start"]
fn listener_process() {
    let Ok(behaviour) = env::var(BEHAVIOUR) else { return };
    if behaviour == IGNORES_SIGTERM {
        signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::new(AtomicBool::new(false))).unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("{PORT_PREFIX}{}", listener.local_addr().unwrap().port());
    // The pipe closes when the test process ends for any reason, so the helper never outlives it.
    io::stdin().read_to_end(&mut Vec::new()).unwrap();
}

pub fn marina_port(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_marina-port"));
    command.args(args);
    command
}

pub fn run_with_input(command: &mut Command, input: &str) -> Output {
    let mut child =
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // The program may end without reading its input, which breaks the pipe.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

/// A pipe whose reader is already gone.
pub fn closed_pipe() -> PipeWriter {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    writer
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}
