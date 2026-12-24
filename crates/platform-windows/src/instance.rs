//! One instance at a time: the running program owns a named mutex. A new process
//! asks the old one to quit, by closing its hidden window, and waits for the mutex.

use std::ptr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE, HWND, WAIT_ABANDONED, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_SYNCHRONIZE, ReleaseMutex, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

use crate::window::CLASS_NAME;
use crate::{Error, last_error};

/// Each session of Windows has its own.
const MUTEX: PCWSTR = w!(r"Local\io.github.oleksiialieksieienko.HotkeyOverlay");

/// How long to wait for the running instance to quit.
const QUIT_WAIT: Duration = Duration::from_secs(5);

/// How often, in milliseconds, to look again for the window of an instance that
/// is still starting.
const STEP: u32 = 50;

/// The right to be the only instance, until dropped.
pub struct Instance {
    mutex: Handle,
    /// Whether another instance was running before.
    pub replaced: bool,
}

/// Makes this process the only instance, first asking a running one to quit and
/// waiting until its process is gone, so that its file is free.
pub fn take_over() -> Result<Instance, Error> {
    let mutex = Handle(unsafe { CreateMutexW(ptr::null(), 0, MUTEX) });
    if mutex.0.is_null() {
        return Err(refused("Cannot look for the running instance"));
    }
    let deadline = Instant::now() + QUIT_WAIT;
    let mut asked: HWND = ptr::null_mut();
    let mut process = None;
    let mut step = 0;
    let mut replaced = false;
    while !wait(&mutex, step)? {
        replaced = true;
        step = STEP;
        if Instant::now() > deadline {
            return Err(too_slow());
        }
        // None while the instance is still starting, or already on its way out.
        let window = unsafe { FindWindowW(CLASS_NAME, ptr::null()) };
        if window.is_null() || window == asked {
            continue;
        }
        process = open_process(window);
        if unsafe { PostMessageW(window, WM_CLOSE, 0, 0) } != 0 {
            asked = window;
        } else if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
            return Err(refused("Cannot ask the running instance to quit"));
        }
    }
    let instance = Instance { mutex, replaced };
    if let Some(process) = process {
        let left = deadline.saturating_duration_since(Instant::now());
        if !wait(&process, left.as_millis() as u32)? {
            return Err(too_slow());
        }
    }
    Ok(instance)
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.mutex.0) };
    }
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Waits up to `milliseconds` to own the mutex or for the process to exit;
/// tells whether that happened.
fn wait(handle: &Handle, milliseconds: u32) -> Result<bool, Error> {
    match unsafe { WaitForSingleObject(handle.0, milliseconds) } {
        // Abandoned: the owner exited without releasing the mutex.
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(true),
        WAIT_TIMEOUT => Ok(false),
        _ => Err(last_error("Cannot wait for the running instance")),
    }
}

/// The process of `window`, to wait for its exit; `None` if it is gone.
fn open_process(window: HWND) -> Option<Handle> {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, &mut id) };
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    (!process.is_null()).then_some(Handle(process))
}

fn too_slow() -> Error {
    format!("The running instance did not quit within {QUIT_WAIT:?}").into()
}

/// [`last_error`] with a hint for the likely reason of a refusal.
fn refused(what: &str) -> Error {
    let denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    let error = last_error(what);
    if denied {
        format!("{error} It may be running as administrator: end it in Task Manager").into()
    } else {
        error
    }
}
