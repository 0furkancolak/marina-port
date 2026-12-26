use std::ptr;

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::error::Error;

/// Up to this number the result is an error code.
const LAST_ERROR_CODE: usize = 32;

/// The system picks the browser that the user has chosen.
pub fn open_in_browser(url: &str) -> Result<(), Error> {
    let wide_url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // SAFETY: the address ends with a zero and outlives the call. Everything else may be null.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            wide_url.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.addr() > LAST_ERROR_CODE { Ok(()) } else { Err(Error::BrowserFailed(url.to_owned())) }
}
