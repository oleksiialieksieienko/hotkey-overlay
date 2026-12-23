//! The terminal the program was started from.

use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// Makes the output visible in the terminal the program was started from, if
/// any: a GUI program does not get its console by itself.
pub fn attach_console() {
    // Fails without a terminal; then there is nobody to print for.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
