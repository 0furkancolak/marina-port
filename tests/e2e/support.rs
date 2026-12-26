use std::env;
use std::io::{self, BufRead, BufReader, PipeWriter, Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::process::{Child, Command, Output, Stdio};

const BEHAVIOUR: &str = "MARINA_PORT_TEST_LISTENER";
#[cfg(unix)]
const IGNORES_SIGTERM: &str = "ignores-sigterm";
const DIES_ON_SIGTERM: &str = "dies-on-sigterm";
const USES_UDP: &str = "uses-udp";
const KILLS_ITS_OWN_PORT: &str = "kills-its-own-port";
#[cfg(windows)]
const LEAVES_ITS_PORT: &str = "leaves-its-port";
#[cfg(windows)]
const KEEPS_WHAT_IT_INHERITED: &str = "keeps-what-it-inherited";
const PORT_PREFIX: &str = "listening on ";
const RELEASED: &str = "released";

/// How a process ends that `marina-port` has closed: by which signal, or on Windows with which code.
#[cfg(unix)]
pub const END_BY_CLOSE: Option<i32> = Some(signal_hook::consts::SIGTERM);
#[cfg(windows)]
pub const END_BY_CLOSE: Option<i32> = Some(1);

/// The start of the first question.
pub const QUESTION: &str = if cfg!(windows) { "End without saving:" } else { "Send SIGTERM to" };

/// A process of our own that listens on a free port. These are the only processes the tests signal.
pub struct ListenerProcess {
    child: Child,
    pub port: u16,
}

impl ListenerProcess {
    pub fn start() -> Self {
        Self::start_with(DIES_ON_SIGTERM)
    }

    #[cfg(unix)]
    pub fn start_ignoring_sigterm() -> Self {
        Self::start_with(IGNORES_SIGTERM)
    }

    /// Ends right away, while a process that it started keeps the port open until this is dropped.
    #[cfg(windows)]
    pub fn start_leaving_its_port() -> Self {
        Self::start_with(LEAVES_ITS_PORT)
    }

    pub fn start_with_udp() -> Self {
        Self::start_with(USES_UDP)
    }

    fn start_with(behaviour: &str) -> Self {
        let mut child =
            helper_command(behaviour).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let port = read_port(&mut child);
        ListenerProcess { child, port }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// The process gives up its port and keeps running.
    pub fn release_port(&mut self) {
        writeln!(self.child.stdin.as_mut().unwrap()).unwrap();
        let mut line = String::new();
        BufReader::new(self.child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), RELEASED);
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Returns what `END_BY_CLOSE` describes.
    pub fn wait_for_end(&mut self) -> Option<i32> {
        let status = self.child.wait().unwrap();
        #[cfg(unix)]
        return std::os::unix::process::ExitStatusExt::signal(&status);
        #[cfg(windows)]
        return status.code();
    }
}

impl Drop for ListenerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn helper_command(behaviour: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--exact", "support::listener_process", "--ignored", "--nocapture"])
        .env(BEHAVIOUR, behaviour);
    command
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
    #[cfg(unix)]
    if behaviour == IGNORES_SIGTERM {
        let is_signalled = std::sync::Arc::default();
        signal_hook::flag::register(signal_hook::consts::SIGTERM, is_signalled).unwrap();
    }
    #[cfg(windows)]
    if behaviour == KEEPS_WHAT_IT_INHERITED {
        // Ends together with the test, which holds the other end.
        io::stdin().read_to_end(&mut Vec::new()).unwrap();
        return;
    }
    if behaviour == USES_UDP {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        return report_port_and_wait(socket.local_addr().unwrap().port(), socket);
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    if behaviour == KILLS_ITS_OWN_PORT {
        return kill_own_port_through_a_shell(port);
    }
    #[cfg(windows)]
    if behaviour == LEAVES_ITS_PORT {
        return leave_to_another_process(port, &listener);
    }
    report_port_and_wait(port, listener);
}

#[cfg(windows)]
#[allow(clippy::zombie_processes, reason = "it is meant to live on")]
fn leave_to_another_process(port: u16, listener: &TcpListener) {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};

    let socket = listener.as_raw_socket() as usize as HANDLE;
    // SAFETY: the socket is open.
    let result = unsafe { SetHandleInformation(socket, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    assert_ne!(result, 0, "{}", io::Error::last_os_error());
    helper_command(KEEPS_WHAT_IT_INHERITED).stdout(Stdio::null()).spawn().unwrap();
    println!("{PORT_PREFIX}{port}");
}

/// Makes this process the grandparent of `marina-port`.
fn kill_own_port_through_a_shell(port: u16) {
    let program = env!("CARGO_BIN_EXE_marina-port");
    let port = port.to_string();
    let output = if cfg!(windows) {
        let end = ["--force", "--yes", "&", "echo", "exit code !errorlevel!"];
        Command::new("cmd").args(["/v:on", "/c", program, "kill", &port]).args(end).output()
    } else {
        let script = "\"$0\" kill \"$1\" --force --yes; echo \"exit code $?\"";
        Command::new("sh").args(["-c", script, program, &port]).output()
    };
    let output = output.unwrap();
    println!("{}{}", stdout(&output), stderr(&output));
}

/// Runs a helper that asks `marina-port` to kill it, and returns what it printed if it survived.
pub fn output_of_killing_an_ancestor() -> Output {
    helper_command(KILLS_ITS_OWN_PORT).stdin(Stdio::null()).output().unwrap()
}

/// Closes `socket` when a line arrives on stdin.
fn report_port_and_wait(port: u16, socket: impl Sized) {
    println!("{PORT_PREFIX}{port}");
    if io::stdin().read_line(&mut String::new()).unwrap() > 0 {
        drop(socket);
        println!("{RELEASED}");
    }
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
