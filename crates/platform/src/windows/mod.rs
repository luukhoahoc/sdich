//! Windows, through its own functions. No other program is started.

#![allow(unsafe_code)]

pub mod clipboard;
pub mod input;
pub mod selection;

use std::ffi::c_void;

use anyhow::{Result, bail};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    MA_NOACTIVATE, SetWindowLongPtrW, WM_MOUSEACTIVATE, WS_EX_NOACTIVATE,
};
use windows::core::PWSTR;

use crate::{ActiveWindow, Point};

/// The pointer in physical pixels.
pub fn pointer() -> Result<Point> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point)? };
    Ok(Point {
        x: point.x as f32,
        y: point.y as f32,
    })
}

/// The window that gets the keys. Its class is the name of its program, such as `chrome`.
pub fn active_window() -> Option<ActiveWindow> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then(|| ActiveWindow {
        address: format!("{:x}", window.0 as usize),
        class: program(window).unwrap_or_default(),
        tagged_terminal: false,
    })
}

fn program(window: HWND) -> Option<String> {
    let mut id = 0;
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let found = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        found.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let name = path.rsplit('\\').next()?.to_lowercase();
    Some(name.trim_end_matches(".exe").to_string())
}

/// Lets the user click in `window` while the app behind it keeps the keyboard. GPUI answers every
/// click with "activate me", so the question is answered before GPUI sees it. Call it on the thread
/// that owns the window.
pub fn keep_inactive(window: isize) -> Result<()> {
    unsafe extern "system" fn answer(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if message == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        unsafe { DefSubclassProc(window, message, wparam, lparam) }
    }

    let window = HWND(window as *mut c_void);
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize);
        if !SetWindowSubclass(window, Some(answer), 1, 0).as_bool() {
            bail!("Windows did not let sdich watch its own popup");
        }
    }
    Ok(())
}
