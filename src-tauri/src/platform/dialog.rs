use windows::core::{w, HSTRING};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

/// Last-resort error message for failures before any window exists.
pub fn fatal(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("WPManager"), MB_OK | MB_ICONERROR) };
}
