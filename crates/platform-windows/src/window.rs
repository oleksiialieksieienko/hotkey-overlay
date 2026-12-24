//! The Overlay window: created once, hidden, and shown with a new picture on
//! every press. It is layered, so each pixel has its own transparency; clicks
//! go through it and it never takes the focus.

use std::ptr;

use hotkey_overlay_core::{Frame, Image};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;
use windows_sys::w;

use crate::screen::Screen;
use crate::{Error, last_error};

/// Posted to the window when the monitors may have changed.
pub const MONITORS_CHANGED: u32 = WM_APP;
/// Posted to the window when the hook has put an event in its channel.
pub const KEY_EVENT: u32 = WM_APP + 1;
/// Posted to the window when the active window may have changed.
pub const ACTIVE_WINDOW_CHANGED: u32 = WM_APP + 2;
/// Posted to the window when the screen got locked.
pub const SCREEN_LOCKED: u32 = WM_APP + 3;
/// Posted to the window when another desktop came up, such as a UAC prompt.
pub const DESKTOP_SWITCHED: u32 = WM_APP + 4;
/// Posted to the window when something in the configuration folder changed.
pub const CONFIG_CHANGED: u32 = WM_APP + 5;

/// The class of the window, by which another process finds it.
pub const CLASS_NAME: PCWSTR = w!("HotkeyOverlay");

/// The window of the Overlay.
pub struct OverlayWindow {
    pub handle: HWND,
}

impl OverlayWindow {
    /// Creates the window, hidden.
    pub fn new() -> Result<Self, Error> {
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(last_error("Cannot register the window class"));
        }
        let handle = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                CLASS_NAME,
                w!("Hotkey Overlay"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if handle.is_null() {
            return Err(last_error("Cannot create the Overlay window"));
        }
        Ok(Self { handle })
    }

    /// Shows `frame` on `screen`, above all other windows.
    pub fn show(&self, frame: &Frame, screen: &Screen) -> Result<(), Error> {
        let bitmap = Bitmap::new(&frame.image)?;
        let position = screen.physical(frame.rect.x, frame.rect.y);
        let size = SIZE {
            cx: frame.image.width as i32,
            cy: frame.image.height as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let updated = unsafe {
            UpdateLayeredWindow(
                self.handle,
                ptr::null_mut(),
                &position,
                &size,
                bitmap.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            )
        };
        if updated == 0 {
            return Err(last_error("Cannot draw the Overlay"));
        }
        // To the top again: another topmost window may have covered it since.
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        if unsafe { SetWindowPos(self.handle, HWND_TOPMOST, 0, 0, 0, 0, flags) } == 0 {
            return Err(last_error("Cannot show the Overlay"));
        }
        Ok(())
    }

    pub fn hide(&self) {
        unsafe { ShowWindow(self.handle, SW_HIDE) };
    }
}

/// An image as a GDI bitmap selected into a device context.
struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    /// What was selected before; it goes back before the bitmap is deleted.
    previous: HGDIOBJ,
}

impl Bitmap {
    fn new(image: &Image) -> Result<Self, Error> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: image.width as i32,
                // Negative: rows go from the top down, as in the image.
                biHeight: -(image.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        if dc.is_null() {
            return Err(last_error("Cannot create a device context"));
        }
        let mut bits = ptr::null_mut();
        let bitmap =
            unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0) };
        if bitmap.is_null() {
            let error = last_error("Cannot create the Overlay bitmap");
            unsafe { DeleteDC(dc) };
            return Err(error);
        }
        // 32 bits per pixel leave no padding between rows, so the bitmap is as
        // long as the image. Windows wants premultiplied B, G, R, A.
        let canvas =
            unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), image.pixels.len()) };
        for (dst, src) in canvas
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(image.pixels.as_chunks::<4>().0)
        {
            *dst = [src[2], src[1], src[0], src[3]];
        }
        let previous = unsafe { SelectObject(dc, bitmap) };
        Ok(Self {
            dc,
            bitmap,
            previous,
        })
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Windows may call this in the middle of a call that shows the window, so it
/// does no work itself: it posts a message for the message loop.
unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            unsafe { PostMessageW(window, MONITORS_CHANGED, 0, 0) };
            0
        }
        WM_WTSSESSION_CHANGE => {
            if wparam == WTS_SESSION_LOCK as WPARAM {
                unsafe { PostMessageW(window, SCREEN_LOCKED, 0, 0) };
            }
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
