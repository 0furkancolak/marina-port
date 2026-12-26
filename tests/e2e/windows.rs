//! What is different on Windows: the console, Ctrl+Break and the missing signals.

use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Console::{
    AllocConsole, CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, COORD, CTRL_BREAK_EVENT, ENABLE_LINE_INPUT,
    GenerateConsoleCtrlEvent, GetConsoleMode, GetConsoleScreenBufferInfo, INPUT_RECORD, INPUT_RECORD_0,
    KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, ReadConsoleOutputCharacterW, WriteConsoleInputW,
};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

use crate::support::{END_BY_CLOSE, ListenerProcess, QUESTION, marina_port, run_with_input, stderr, stdout};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A key by the number that Windows gives it, and the character that it types.
type Key = (u16, char);
const DOWN: Key = (0x28, '\0');

#[test]
fn connected_udp_sockets_are_refused_with_a_reason() {
    let output = marina_port(&["connections", "--udp"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("does not tell which UDP sockets are connected"), "{}", stderr(&output));
}

/// The kernel holds this port on every Windows for shared folders.
#[test]
fn windows_itself_is_never_ended() {
    const SHARED_FOLDERS: &str = "445";
    let output = run_with_input(&mut marina_port(&["kill", SHARED_FOLDERS]), "");
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("which is Windows itself"), "{}", stderr(&output));
    assert!(!stdout(&output).contains("[y/N]"), "{}", stdout(&output));
}

#[test]
fn port_of_an_ended_process_is_shown_but_nobody_is_ended_for_it() {
    let mut listener = ListenerProcess::start_leaving_its_port();
    let started = Instant::now();
    while listener.is_running() {
        assert!(started.elapsed() < TIMEOUT, "the first owner did not end");
        thread::sleep(Duration::from_millis(20));
    }
    let port = listener.port.to_string();
    let info = stdout(&marina_port(&["info", &port]).output().unwrap());
    assert!(info.contains(&format!("(ended) (PID {})", listener.pid())), "{info}");
    assert!(info.lines().any(|line| line.split_whitespace().eq(["Parent", "-"])), "{info}");

    let output = marina_port(&["kill", &port, "--yes"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("it has ended"), "{}", stderr(&output));
    assert!(marina_port(&[&port]).output().unwrap().status.success(), "the port is gone");
}

/// The console is shared by all tests, so one test does everything with the live screen.
#[test]
fn live_screen_works_in_a_console() {
    // This fails if there is a console already, which is fine.
    // SAFETY: the call takes nothing.
    unsafe { AllocConsole() };
    let input = open("CONIN$");
    let original = mode_of(&input);
    let mut listener = ListenerProcess::start();

    let mut watch = start_watch(&input, listener.port);
    wait_for_text(&listener.pid().to_string());
    assert_eq!(mode_of(&input) & ENABLE_LINE_INPUT, 0);
    press(&input, DOWN);
    press(&input, (0, 'x'));
    wait_for_text(QUESTION);
    press(&input, (0, 'n'));
    wait_for_text("no signal was sent");
    assert!(listener.is_running());

    press(&input, (0, 'x'));
    wait_for_text(QUESTION);
    press(&input, (0, 'y'));
    wait_for_text("released port");
    assert_eq!(listener.wait_for_end(), END_BY_CLOSE);
    press(&input, (0, 'q'));
    assert!(wait_for_exit(&mut watch).success());
    assert_eq!(mode_of(&input), original);

    let next = ListenerProcess::start();
    let mut watch = start_watch(&input, next.port);
    wait_for_text(&next.pid().to_string());
    // SAFETY: the call takes plain integers, and the child is still held here.
    assert_ne!(unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, watch.id()) }, 0);
    assert!(wait_for_exit(&mut watch).success());
    assert_eq!(mode_of(&input), original);
}

fn start_watch(input: &File, port: u16) -> Child {
    marina_port(&["watch", &port.to_string()])
        .stdin(input.try_clone().unwrap())
        .stdout(open("CONOUT$"))
        .creation_flags(CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .unwrap()
}

fn wait_for_exit(watch: &mut Child) -> ExitStatus {
    let started = Instant::now();
    loop {
        if let Some(status) = watch.try_wait().unwrap() {
            return status;
        }
        if started.elapsed() > TIMEOUT {
            watch.kill().unwrap();
            panic!("watch did not end:\n{}", screen_text());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[track_caller]
fn wait_for_text(expected: &str) {
    let started = Instant::now();
    while !screen_text().contains(expected) {
        assert!(started.elapsed() < TIMEOUT, "waited in vain for {expected:?}:\n{}", screen_text());
        thread::sleep(Duration::from_millis(20));
    }
}

/// The live screen has a buffer of its own, so the active one is opened anew every time.
fn screen_text() -> String {
    let screen = open("CONOUT$");
    let mut facts = CONSOLE_SCREEN_BUFFER_INFO::default();
    // SAFETY: the console is open and `facts` outlives the call.
    assert_ne!(unsafe { GetConsoleScreenBufferInfo(screen.as_raw_handle(), &mut facts) }, 0);
    let window = facts.srWindow;
    let mut line = vec![0; usize::try_from(facts.dwSize.X).unwrap()];
    let mut text = String::new();
    for row in window.Top..=window.Bottom {
        let start = COORD { X: 0, Y: row };
        let mut length = 0;
        // SAFETY: the pointer and the length describe `line`, and `length` outlives the call.
        let result = unsafe {
            ReadConsoleOutputCharacterW(
                screen.as_raw_handle(),
                line.as_mut_ptr(),
                line.len().try_into().unwrap(),
                start,
                &mut length,
            )
        };
        assert_ne!(result, 0, "{}", std::io::Error::last_os_error());
        text += String::from_utf16_lossy(&line[..length as usize]).trim_end();
        text.push('\n');
    }
    text
}

fn open(name: &str) -> File {
    File::options().read(true).write(true).open(name).unwrap()
}

fn mode_of(console: &File) -> CONSOLE_MODE {
    let mut mode = 0;
    // SAFETY: the console is open and `mode` outlives the call.
    assert_ne!(unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) }, 0);
    mode
}

fn press(console: &File, key: Key) {
    // Windows tells about both, and only one of them may count.
    let records = [key_record(key, true), key_record(key, false)];
    let mut written = 0;
    // SAFETY: the pointer and the length describe `records`, and `written` outlives the call.
    let result = unsafe {
        WriteConsoleInputW(
            console.as_raw_handle(),
            records.as_ptr(),
            records.len().try_into().unwrap(),
            &mut written,
        )
    };
    assert_ne!(result, 0, "{}", std::io::Error::last_os_error());
}

fn key_record((number, character): Key, is_down: bool) -> INPUT_RECORD {
    let mut units = [0; 2];
    character.encode_utf16(&mut units);
    let [unit, _] = units;
    let key = KEY_EVENT_RECORD {
        bKeyDown: is_down.into(),
        wRepeatCount: 1,
        wVirtualKeyCode: number,
        wVirtualScanCode: 0,
        uChar: KEY_EVENT_RECORD_0 { UnicodeChar: unit },
        dwControlKeyState: 0,
    };
    INPUT_RECORD { EventType: KEY_EVENT as u16, Event: INPUT_RECORD_0 { KeyEvent: key } }
}
