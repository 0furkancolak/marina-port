//! The account that a process runs under.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};

use super::{Pid, open_process};

/// Longer than any name of an account or a domain.
const MAX_NAME_LENGTH: usize = 257;
/// Room for a `TOKEN_USER` and the longest id that it points to, in units that align it.
const TOKEN_USER_WORDS: usize = 32;

/// `None` if this program may not look, as for the services of Windows.
pub fn user_of(pid: Pid) -> Option<String> {
    let process = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let token = open_token(process.as_raw_handle()).ok()?;
    account_name(&token).ok()
}

fn open_token(process: HANDLE) -> io::Result<OwnedHandle> {
    let mut token = ptr::null_mut();
    // SAFETY: the process handle is open and `token` outlives the call. The new handle belongs to
    // nobody else.
    unsafe {
        check(OpenProcessToken(process, TOKEN_QUERY, &mut token))?;
        Ok(OwnedHandle::from_raw_handle(token))
    }
}

fn account_name(token: &OwnedHandle) -> io::Result<String> {
    let mut buffer = [0_u64; TOKEN_USER_WORDS];
    let mut needed = 0;
    let mut name = [0_u16; MAX_NAME_LENGTH];
    let mut name_length = MAX_NAME_LENGTH as u32;
    let mut domain = [0_u16; MAX_NAME_LENGTH];
    let mut domain_length = MAX_NAME_LENGTH as u32;
    let mut kind: SID_NAME_USE = 0;
    // SAFETY: every pointer comes with the size of its buffer. The first call fills `buffer` with a
    // `TOKEN_USER`, whose id points into the same buffer, which outlives the second call.
    unsafe {
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut needed,
        ))?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        check(LookupAccountSidW(
            ptr::null(),
            user.User.Sid,
            name.as_mut_ptr(),
            &mut name_length,
            domain.as_mut_ptr(),
            &mut domain_length,
            &mut kind,
        ))?;
    }
    Ok(String::from_utf16_lossy(&name[..name_length as usize]))
}

fn check(result: windows_sys::core::BOOL) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
