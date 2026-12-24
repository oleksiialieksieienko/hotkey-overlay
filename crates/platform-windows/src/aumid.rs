//! The AppUserModelID (AUMID) of a window or a process: what tells apart
//! packaged apps and PWAs that share an executable.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HWND, PROPERTYKEY};
use windows_sys::Win32::Storage::Packaging::Appx::{
    APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId,
};
use windows_sys::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows_sys::Win32::System::Variant::VT_LPWSTR;
use windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow;
use windows_sys::core::{GUID, HRESULT};

/// `IID_IPropertyStore`.
const PROPERTY_STORE: GUID = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);

/// `PKEY_AppUserModel_ID`.
const APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

/// The methods of the COM interface `IPropertyStore`, which `windows-sys` does
/// not have; the ones not called here only keep their place.
#[repr(C)]
struct PropertyStoreMethods {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(this: *mut c_void) -> u32,
    get_count: *const c_void,
    get_at: *const c_void,
    get_value: unsafe extern "system" fn(
        this: *mut c_void,
        key: *const PROPERTYKEY,
        value: *mut PROPVARIANT,
    ) -> HRESULT,
    set_value: *const c_void,
    commit: *const c_void,
}

/// The AUMID the program set on `window`, as browsers do for PWAs. COM must be
/// initialized on this thread.
pub fn of_window(window: HWND) -> Option<String> {
    let mut store = ptr::null_mut();
    if unsafe { SHGetPropertyStoreForWindow(window, &PROPERTY_STORE, &mut store) } < 0 {
        return None;
    }
    let mut value = PROPVARIANT::default();
    // A COM object starts with a pointer to its methods. A property that is not
    // set gives success and an empty value.
    let aumid = unsafe {
        let methods = &**store.cast::<*const PropertyStoreMethods>();
        let result = (methods.get_value)(store, &APP_USER_MODEL_ID, &mut value);
        (methods.release)(store);
        let value = &value.Anonymous.Anonymous;
        (result >= 0 && value.vt == VT_LPWSTR && !value.Anonymous.pwszVal.is_null())
            .then(|| from_wide_ptr(value.Anonymous.pwszVal))
    };
    unsafe { PropVariantClear(&mut value) };
    aumid.filter(|aumid| !aumid.is_empty())
}

/// The AUMID of a packaged `process`; other processes have none.
pub fn of_process(process: HANDLE) -> Option<String> {
    let mut buffer = [0; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize];
    let mut length = buffer.len() as u32;
    let result = unsafe { GetApplicationUserModelId(process, &mut length, buffer.as_mut_ptr()) };
    // The length counts the terminating zero.
    (result == ERROR_SUCCESS && length > 1)
        .then(|| String::from_utf16_lossy(&buffer[..length as usize - 1]))
}

/// The text at `text`, which ends with a zero.
unsafe fn from_wide_ptr(text: *const u16) -> String {
    let length = (0..).take_while(|&i| unsafe { *text.add(i) } != 0).count();
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) })
}
