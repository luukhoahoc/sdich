//! Windows, through its own functions. No other program is started.

#![allow(unsafe_code)]

pub mod clipboard;
pub mod hotkeys;
pub mod input;
mod mouse;
pub mod selection;
pub mod session;
pub mod watch;

use std::ffi::c_void;

use anyhow::{Result, bail};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetCursorPos, GetForegroundWindow,
    GetWindowLongPtrW, GetWindowThreadProcessId, InternalGetWindowText, MA_NOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    USER_DEFAULT_SCREEN_DPI, WM_MOUSEACTIVATE, WS_EX_NOACTIVATE, WS_POPUP, WS_VISIBLE,
    WindowFromPoint,
};
use windows::core::{BOOL, PWSTR};

use crate::{ActiveWindow, Monitor, Point, Selection};

/// The desktop of Windows. Everything is asked for when it is needed.
#[derive(Clone)]
pub struct Desktop;

/// Watches for clicks until it is dropped.
pub struct ClickWatch {
    _listener: mouse::Listener,
}

impl Desktop {
    pub fn discover() -> Result<Self> {
        Ok(Self)
    }

    /// The pointer and the monitor it is on, without the taskbar. Both are in the logical pixels of
    /// that monitor.
    pub fn pointer(&self) -> Result<(Point, Monitor)> {
        let mut at = POINT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        let (mut dpi, mut dpi_y) = (0, 0);
        let monitor = unsafe {
            GetCursorPos(&mut at)?;
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(monitor, &mut info).ok()?;
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y)?;
            monitor
        };
        let scale = dpi as f32 / USER_DEFAULT_SCREEN_DPI as f32;
        let area = info.rcWork;
        let monitor = Monitor {
            name: (monitor.0 as u64).to_string(),
            x: area.left as f32 / scale,
            y: area.top as f32 / scale,
            width: (area.right - area.left) as f32 / scale,
            height: (area.bottom - area.top) as f32 / scale,
        };
        let pointer = Point {
            // The pointer may be on the taskbar.
            x: at.x.clamp(area.left, area.right) as f32 / scale,
            y: at.y.clamp(area.top, area.bottom) as f32 / scale,
        };
        Ok((pointer, monitor))
    }

    pub fn active_window(&self) -> Result<Option<ActiveWindow>> {
        Ok(active_window())
    }

    /// `may_copy` must be false for a terminal: Ctrl+C stops the program that runs there.
    pub fn selection(&self, may_copy: bool) -> Result<Selection> {
        selection::read(may_copy)
    }

    /// `paste` lets go of the keys that the user holds.
    pub fn wait_for_release(&self) -> Result<bool> {
        Ok(true)
    }

    pub fn paste(&self) -> Result<()> {
        input::paste()
    }

    /// Calls `clicked` for every mouse press outside the window of sdich with this title.
    pub fn watch_clicks_outside(
        &self,
        title: &'static str,
        clicked: impl Fn() + Send + 'static,
    ) -> Result<ClickWatch> {
        let listener = mouse::listen(move |press| {
            let inside = || is_own_window(press.at) && title_at(press.at) == title;
            if press.button != mouse::Button::LeftUp && !inside() {
                clicked();
            }
        })?;
        Ok(ClickWatch {
            _listener: listener,
        })
    }
}

fn window_at(point: POINT) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) }
}

fn is_own_window(point: POINT) -> bool {
    process_of(window_at(point)) == std::process::id()
}

/// Reads the title without asking the window, which could be busy.
fn title_at(point: POINT) -> String {
    let mut title = [0u16; 64];
    let length = unsafe { InternalGetWindowText(window_at(point), &mut title) };
    String::from_utf16_lossy(&title[..length as usize])
}

/// Moves and resizes a window, in physical pixels. It does not become active.
pub fn move_window(window: isize, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
    unsafe {
        SetWindowPos(
            HWND(window as *mut c_void),
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
        )?;
    }
    Ok(())
}

/// Gives the frame of a window the dark or the light colours of Windows.
pub fn paint_frame(window: isize, dark: bool) -> Result<()> {
    let dark = BOOL::from(dark);
    unsafe {
        DwmSetWindowAttribute(
            HWND(window as *mut c_void),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        )?;
    }
    Ok(())
}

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

fn process_of(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    id
}

fn program(window: HWND) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let process =
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_of(window)).ok()?;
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
        // GPUI leaves an invisible frame around it, which cuts the content. It goes away with the
        // next `move_window`.
        let shown = GetWindowLongPtrW(window, GWL_STYLE) & WS_VISIBLE.0 as isize;
        SetWindowLongPtrW(window, GWL_STYLE, shown | WS_POPUP.0 as isize);
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize);
        if !SetWindowSubclass(window, Some(answer), 1, 0).as_bool() {
            bail!("Windows did not let sdich watch its own popup");
        }
    }
    Ok(())
}
