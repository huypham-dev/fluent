//! Global key presses on Windows, read as raw input instead of through a keyboard hook.
//!
//! A low-level keyboard hook in this process stops Unikey and similar Vietnamese typing tools
//! from converting what is typed into this app's own windows, so the keyboard is only
//! listened to here: a hidden window gets every key, and nothing is intercepted.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::thread;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT,
    RIM_TYPEKEYBOARD, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, RegisterClassW,
    TranslateMessage, WM_INPUT, WNDCLASSW,
};

const BREAK: u16 = 1;
type KeyCallback = Box<dyn Fn(u32, bool) + Send + Sync>;
static ON_KEY: OnceLock<KeyCallback> = OnceLock::new();

/// Calls `on_key(virtual_key, is_down)` for every key typed on a keyboard. Keys that other
/// programs send, such as a typing tool's replacements, are left out.
pub fn start(on_key: impl Fn(u32, bool) + Send + Sync + 'static) -> Result<(), String> {
    ON_KEY.set(Box::new(on_key)).map_err(|_| "The key listener is already running.".to_string())?;
    let (ready, started) = mpsc::channel();
    thread::Builder::new()
        .name("fluent-keys".into())
        .spawn(move || unsafe {
            let class: Vec<u16> = "FluentRawKeys\0".encode_utf16().collect();
            let module = GetModuleHandleW(null());
            let window_class = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: module,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&window_class);
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                module,
                null(),
            );
            let keyboard =
                RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: window };
            if window.is_null() || RegisterRawInputDevices(&keyboard, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                let _ = ready.send(Err("The keyboard listener could not be started.".to_string()));
                return;
            }
            let _ = ready.send(Ok(()));
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        })
        .map_err(|e| e.to_string())?;
    started.recv().map_err(|e| e.to_string())?
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        // u64 words keep the buffer aligned for RAWINPUT.
        let mut size = 0u32;
        let header = size_of::<RAWINPUTHEADER>() as u32;
        unsafe { GetRawInputData(lparam as HRAWINPUT, RID_INPUT, null_mut(), &mut size, header) };
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let read = unsafe {
            GetRawInputData(lparam as HRAWINPUT, RID_INPUT, buffer.as_mut_ptr() as *mut c_void, &mut size, header)
        };
        if size > 0 && read == size {
            let raw = unsafe { &*(buffer.as_ptr() as *const RAWINPUT) };
            // A keyboard that is not a device (null handle) is a program sending keys.
            if raw.header.dwType == RIM_TYPEKEYBOARD && !raw.header.hDevice.is_null() {
                let key = unsafe { raw.data.keyboard };
                if let Some(on_key) = ON_KEY.get() {
                    on_key(u32::from(key.VKey), key.Flags & BREAK == 0);
                }
            }
        }
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
