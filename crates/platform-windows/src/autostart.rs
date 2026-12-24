//! Starting with the session: a value in the `Run` key of the current user.
//! Turning it off in Windows itself leaves the value and is noted in another
//! key, so it stays off after another `install`.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Where Windows notes which of the values in [`KEY`] are turned off.
const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const VALUE: PCWSTR = w!("HotkeyOverlay");

/// Has Windows start `binary` when the user signs in.
pub fn enable(binary: &Path) -> io::Result<()> {
    // Quoted: the path may have spaces.
    let quote = u16::from(b'"');
    let command: Vec<u16> = std::iter::once(quote)
        .chain(binary.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect();
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            VALUE,
            REG_SZ,
            command.as_ptr().cast(),
            size_of_val(command.as_slice()) as u32,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

/// Whether the person turned the start off in Windows.
pub fn is_turned_off() -> bool {
    // Undocumented: 12 bytes, and the first one is odd when it is off.
    let mut state = [0u8; 12];
    let mut length = state.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            VALUE,
            RRF_RT_REG_BINARY,
            ptr::null_mut(),
            state.as_mut_ptr().cast(),
            &mut length,
        )
    };
    status == ERROR_SUCCESS && state[0] & 1 == 1
}

/// Undoes [`enable`], and forgets whether it was turned off; tells whether
/// there was anything to undo.
pub fn disable() -> io::Result<bool> {
    delete(APPROVED)?;
    delete(KEY)
}

fn delete(key: PCWSTR) -> io::Result<bool> {
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE) } {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}
