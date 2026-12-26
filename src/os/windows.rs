use std::fmt;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, GetLastError, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, IsProcessCritical, OpenProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
    WaitForSingleObject,
};

use super::Refusal;

mod account;
mod browser;
mod console;

pub use account::user_of;
pub use browser::open_in_browser;
pub use console::stop_on_signals;

/// The kernel. It holds the ports of drivers and of the web server inside Windows.
pub const FIRST_PROCESS: Pid = Pid::from_raw(4);
pub const FIRST_PROCESS_NAME: &str = "which is Windows itself";

/// Windows cannot ask a program without a window to end, so there is no gentler way.
pub const FIRST_SIGNAL: Signal = Signal::Terminate;
pub const STRONGEST_SIGNAL: Signal = Signal::Terminate;

pub const HINT_FOR_MORE_RIGHTS: &str = "a terminal with administrator rights";
/// Windows tells everyone about every port.
pub const HIDDEN_LISTENERS: &str = "";

/// A time as Windows counts it, in steps of 100 nanoseconds since 1601.
pub type SystemTicks = i64;
pub const TICKS_PER_MILLISECOND: SystemTicks = 10_000;

/// The same as `taskkill /f` uses.
const EXIT_CODE_OF_ENDED: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pid(i32);

impl Pid {
    pub const fn from_raw(pid: i32) -> Self {
        Pid(pid)
    }

    pub const fn as_raw(self) -> i32 {
        self.0
    }

    /// Windows counts processes without a sign.
    pub const fn from_system(pid: u32) -> Self {
        Pid(pid.cast_signed())
    }

    pub const fn to_system(self) -> u32 {
        self.0.cast_unsigned()
    }
}

impl fmt::Display for Pid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_system().fmt(f)
    }
}

pub fn getpid() -> Pid {
    Pid::from_system(std::process::id())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Terminate,
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Signal::Terminate => f.write_str("a forced end"),
        }
    }
}

/// A process that is about to be ended. As long as this exists, its PID cannot pass to another one.
pub struct Target(OwnedHandle);

impl Target {
    pub fn open(pid: Pid) -> Result<Self, Refusal> {
        let rights = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let process = open_process(pid, rights).map_err(|code| match code {
            ERROR_INVALID_PARAMETER => Refusal::Gone,
            code => refusal(code),
        })?;
        Ok(Target(process))
    }

    pub fn send(&self, signal: Signal) -> Result<(), Refusal> {
        let Signal::Terminate = signal;
        if self.has_ended() {
            return Err(Refusal::Gone);
        }
        if self.is_critical()? {
            return Err(Refusal::Critical);
        }
        // SAFETY: the handle is open.
        match unsafe { TerminateProcess(self.0.as_raw_handle(), EXIT_CODE_OF_ENDED) } {
            0 => Err(refusal(last_error())),
            _ => Ok(()),
        }
    }

    fn has_ended(&self) -> bool {
        // SAFETY: the handle is open. The call does not wait.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }

    fn is_critical(&self) -> Result<bool, Refusal> {
        let mut is_critical = 0;
        // SAFETY: the handle is open and `is_critical` outlives the call.
        match unsafe { IsProcessCritical(self.0.as_raw_handle(), &mut is_critical) } {
            0 => Err(refusal(last_error())),
            _ => Ok(is_critical != 0),
        }
    }
}

fn open_process(pid: Pid, rights: PROCESS_ACCESS_RIGHTS) -> Result<OwnedHandle, WIN32_ERROR> {
    // SAFETY: the call takes no pointers. The new handle belongs to nobody else.
    unsafe {
        let handle = OpenProcess(rights, 0, pid.to_system());
        if handle.is_null() { Err(last_error()) } else { Ok(OwnedHandle::from_raw_handle(handle)) }
    }
}

/// `None` if this program may not look.
pub fn start_of(pid: Pid) -> Option<SystemTicks> {
    let process = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let mut created = FILETIME::default();
    let mut unused = [FILETIME::default(); 3];
    let [ended, in_kernel, in_program] = &mut unused;
    // SAFETY: the handle is open and all four times outlive the call.
    let result =
        unsafe { GetProcessTimes(process.as_raw_handle(), &mut created, ended, in_kernel, in_program) };
    (result != 0).then(|| i64::from(created.dwHighDateTime) << u32::BITS | i64::from(created.dwLowDateTime))
}

fn refusal(code: WIN32_ERROR) -> Refusal {
    match code {
        ERROR_ACCESS_DENIED => Refusal::NotPermitted,
        code => Refusal::Failed(io::Error::from_raw_os_error(code.cast_signed()).to_string()),
    }
}

fn last_error() -> WIN32_ERROR {
    // SAFETY: the call takes nothing.
    unsafe { GetLastError() }
}

/// The start of the question, followed by the processes.
pub fn request(_signal: Signal) -> String {
    "End without saving:".to_owned()
}

/// The start of the report, followed by the process.
pub fn report(_signal: Signal) -> String {
    "Ended".to_owned()
}
