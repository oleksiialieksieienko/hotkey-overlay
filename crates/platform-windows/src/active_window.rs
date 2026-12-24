//! The active (foreground) window: its App, title and position, and events
//! when they change.

use std::cell::Cell;
use std::ptr;

use hotkey_overlay_core::{ActiveWindow, AppKeys, WindowGeometry};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE, HWND, RECT,
};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

use crate::screen::Screen;
use crate::{Error, aumid, last_error, monitors};

/// The process that draws the frames of UWP apps; the app itself is another one.
const UWP_FRAME_HOST: &str = "ApplicationFrameHost.exe";

/// Where to report changes.
#[derive(Clone, Copy)]
struct Target {
    window: HWND,
    message: u32,
}

thread_local! {
    static TARGET: Cell<Option<Target>> = const { Cell::new(None) };
    /// Whether a message is posted and not handled yet: dragging a window makes
    /// many events, one message is enough for all.
    static POSTED: Cell<bool> = const { Cell::new(false) };
    /// The window the last event named as the active one, until it is read. The
    /// event may come some milliseconds before `GetForegroundWindow` agrees.
    static ACTIVATED: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// Stands for the windows of all processes in [`watch_events`].
const ANY_PROCESS: u32 = 0;

/// Watches which window is active, and the title and position of that window.
pub struct ActiveWindowWatch {
    /// The process of the window whose title and position are watched, and the
    /// hook. Events of all processes would wake the program on every mouse
    /// move, as the pointer is an object with a position too.
    /// Wine takes such a hook but gives it no events.
    followed: Option<(u32, HWINEVENTHOOK)>,
    /// The window read last and whether it is an elevated one.
    last: Option<(HWND, bool)>,
}

impl ActiveWindowWatch {
    /// Starts watching, until the program exits. When something may have
    /// changed, posts `message` to `window`, which belongs to this thread; the
    /// answer to it is [`read`](Self::read).
    pub fn start(window: HWND, message: u32) -> Result<Self, Error> {
        TARGET.set(Some(Target { window, message }));
        // For the AUMID of windows. On failure they are only read without it.
        if unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) } < 0 {
            log::warn!("Cannot initialize COM: PWAs may not be recognised");
        }
        if watch_events(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            ANY_PROCESS,
        )
        .is_null()
        {
            return Err(last_error("Cannot watch the active window"));
        }
        Ok(Self {
            followed: None,
            last: None,
        })
    }

    /// The active window now, on one of `screens`; `None` if there is none.
    pub fn read(&mut self, screens: &[Screen]) -> Option<ActiveWindow> {
        // Before reading, so that a later change posts a new message.
        POSTED.set(false);
        let window = ACTIVATED
            .take()
            .filter(|&window| unsafe { IsWindow(window) } != 0)
            .unwrap_or_else(|| unsafe { GetForegroundWindow() });
        if window.is_null() {
            self.last = None;
            return None;
        }
        if self.last.is_none_or(|(last, _)| last != window) {
            self.last = Some((window, is_elevated(window)));
        }
        self.follow(window);
        Some(ActiveWindow {
            keys: keys(window),
            title: title(window),
            geometry: geometry(window, screens),
        })
    }

    /// Whether the window read last runs with more rights than this program, as
    /// one started by an administrator does. Windows keeps what is typed in it
    /// from the keyboard hook.
    pub fn is_elevated(&self) -> bool {
        self.last.is_some_and(|(_, elevated)| elevated)
    }

    /// Watches the title and position of `window` instead of the previous one's.
    fn follow(&mut self, window: HWND) {
        let process = process_of(window);
        // The window is gone; the next active one comes with an event.
        if process == 0 {
            return;
        }
        if self
            .followed
            .is_some_and(|(followed, _)| followed == process)
        {
            return;
        }
        if let Some((_, hook)) = self.followed.take() {
            unsafe { UnhookWinEvent(hook) };
        }
        // The two events are neighbours.
        let hook = watch_events(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_NAMECHANGE,
            process,
        );
        if hook.is_null() {
            let error = last_error("Cannot watch the title of the active window");
            log::debug!("{error}");
        } else {
            self.followed = Some((process, hook));
        }
    }
}

/// Has [`on_event`] called on this thread for the events `first` to `last` of
/// the windows of `process`.
fn watch_events(first: u32, last: u32, process: u32) -> HWINEVENTHOOK {
    unsafe {
        SetWinEventHook(
            first,
            last,
            ptr::null_mut(),
            Some(on_event),
            process,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    // Buttons, carets and other windows have names and positions too.
    if object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        ACTIVATED.set(Some(window));
    } else if window != unsafe { GetForegroundWindow() } {
        return;
    }
    if POSTED.get() {
        return;
    }
    if let Some(Target { window, message }) = TARGET.get() {
        POSTED.set(unsafe { PostMessageW(window, message, 0, 0) } != 0);
    }
}

/// The id of the process `window` belongs to; 0 if the window is gone.
fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process
}

/// What identifies the App of `window`; what Windows does not tell stays empty.
fn keys(window: HWND) -> AppKeys {
    let mut process = Process::of(window);
    let mut exe = process.as_ref().and_then(Process::exe);
    if exe
        .as_ref()
        .is_some_and(|exe| exe.eq_ignore_ascii_case(UWP_FRAME_HOST))
    {
        // The window of the UWP app itself is inside the frame. There is none
        // while the app is starting or minimized; the frame is all we know then.
        let inner = unsafe {
            FindWindowExW(
                window,
                ptr::null_mut(),
                w!("Windows.UI.Core.CoreWindow"),
                ptr::null(),
            )
        };
        if !inner.is_null()
            && let Some(app) = Process::of(inner)
            && let Some(app_exe) = app.exe()
        {
            process = Some(app);
            exe = Some(app_exe);
        }
    }
    let aumid =
        aumid::of_window(window).or_else(|| process.and_then(|p| aumid::of_process(p.handle)));
    AppKeys::Windows {
        exe: exe.unwrap_or_default(),
        aumid: aumid.unwrap_or_default(),
        window_class: class(window),
    }
}

/// Whether the process of `window` runs at a higher integrity level than this one.
fn is_elevated(window: HWND) -> bool {
    let own = integrity_level(unsafe { GetCurrentProcess() });
    let Some(process) = Process::of(window) else {
        // Denied for a process of another account; other errors mean it is gone.
        return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    };
    match (integrity_level(process.handle), own) {
        (Some(level), Some(own)) => level > own,
        // Windows does not let a process ask about one with more rights.
        (None, Some(_)) => true,
        (_, None) => false,
    }
}

/// The integrity level of `process`: the more rights, the higher.
fn integrity_level(process: HANDLE) -> Option<u32> {
    let mut token = ptr::null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    // The label and, after it, the security identifier it points to: at most 68
    // bytes. Of `u64`, to be aligned for the pointer.
    let mut buffer = [0u64; 16];
    let mut length = 0;
    let found = unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut length,
        )
    };
    unsafe { CloseHandle(token) };
    if found == 0 {
        return None;
    }
    // Windows filled the buffer; the level is the last part of the identifier.
    unsafe {
        let sid = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let parts = *GetSidSubAuthorityCount(sid);
        Some(*GetSidSubAuthority(sid, u32::from(parts) - 1))
    }
}

/// A process opened to ask what it runs.
struct Process {
    handle: HANDLE,
}

impl Process {
    /// The process of `window`; `None` if Windows does not let us ask.
    fn of(window: HWND) -> Option<Self> {
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_of(window)) };
        (!handle.is_null()).then_some(Self { handle })
    }

    /// The file name of the executable.
    fn exe(&self) -> Option<String> {
        // The longest path Windows has.
        let mut buffer = vec![0; 32768];
        let mut length = buffer.len() as u32;
        let found = unsafe {
            QueryFullProcessImageNameW(
                self.handle,
                PROCESS_NAME_WIN32,
                buffer.as_mut_ptr(),
                &mut length,
            )
        };
        if found == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

fn class(window: HWND) -> String {
    // The longest class name is 256 characters.
    let mut buffer = [0; 257];
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length as usize])
}

/// The title as Windows keeps it: for a window of another program this does not
/// wait for that program.
fn title(window: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(window) };
    let mut buffer = vec![0; length as usize + 1];
    let length = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length as usize])
}

fn geometry(window: HWND, screens: &[Screen]) -> WindowGeometry {
    let mut rect = RECT::default();
    // What is seen of the window: `GetWindowRect` adds invisible borders.
    let result = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if result < 0 {
        unsafe { GetWindowRect(window, &mut rect) };
    }
    let zoomed = unsafe { IsZoomed(window) } != 0;
    let monitor = monitors::id(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) });
    match screens.iter().find(|s| s.monitor.id == monitor) {
        Some(screen) => screen.window_geometry(rect, zoomed),
        // A monitor the core does not know yet; the window is read again when it does.
        None => WindowGeometry {
            monitor: None,
            x: rect.left,
            y: rect.top,
            width: (rect.right - rect.left).max(0) as u32,
            height: (rect.bottom - rect.top).max(0) as u32,
            maximized: zoomed,
        },
    }
}
