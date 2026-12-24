//! The terminal the program was started from.

use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
    STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};

/// The input, output and errors of this program.
pub const STD_HANDLES: [STD_HANDLE; 3] = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];

/// Makes the output visible in the terminal the program was started from, if
/// any: a GUI program does not get its console by itself. Output redirected to
/// a file or another program still goes there.
pub fn attach_console() {
    let before = STD_HANDLES.map(|which| unsafe { GetStdHandle(which) });
    // Fails without a terminal; then there is nobody to print for.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    // Windows has replaced them all with the console, redirected or not.
    for (which, handle) in STD_HANDLES.into_iter().zip(before) {
        // Unknown: there was none.
        if unsafe { GetFileType(handle) } != FILE_TYPE_UNKNOWN {
            unsafe { SetStdHandle(which, handle) };
        }
    }
}
