use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::core::BOOL;

const HANDLED: BOOL = 1;

/// Windows gives the handler nothing that could lead to the flag.
static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Raises the flag instead of ending the program.
pub fn stop_on_signals() -> io::Result<Arc<AtomicBool>> {
    let stop = Arc::clone(STOP.get_or_init(Arc::default));
    // SAFETY: the handler is a function that lives as long as the program.
    match unsafe { SetConsoleCtrlHandler(Some(handle), 1) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(stop),
    }
}

/// Windows calls this on a thread of its own.
unsafe extern "system" fn handle(event: u32) -> BOOL {
    if let Some(stop) = STOP.get() {
        stop.store(true, Ordering::Relaxed);
    }
    if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        wait_for_end_of_program();
    }
    HANDLED
}

/// After a closed window Windows ends the program as soon as the handler returns, and after a few
/// seconds anyway. A signal that the user has confirmed is still sent until then.
fn wait_for_end_of_program() -> ! {
    loop {
        thread::park();
    }
}
