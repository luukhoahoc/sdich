//! Mouse buttons in every window. Windows calls a hook for them, and a slow hook makes the pointer
//! stutter, so a handler only looks and sends a message.

use std::cell::RefCell;
use std::sync::mpsc;

use anyhow::{Context, Result};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    LeftDown,
    LeftUp,
    OtherDown,
}

pub struct Press {
    pub button: Button,
    pub at: POINT,
    /// Milliseconds, only for the distance to another press.
    pub time: u32,
}

type Handler = Box<dyn FnMut(Press)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// Listens until it is dropped.
pub struct Listener {
    thread: u32,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

pub fn listen(handler: impl FnMut(Press) + Send + 'static) -> Result<Listener> {
    let (sender, started) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let mut message = MSG::default();
        // Makes the queue that `drop` posts to.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        HANDLER.set(Some(Box::new(handler)));
        let hook = GetModuleHandleW(None).and_then(|module| {
            SetWindowsHookExW(WH_MOUSE_LL, Some(report), Some(module.into()), 0)
        });
        let hook = match hook {
            Ok(hook) => hook,
            Err(error) => {
                let _ = sender.send(Err(error));
                return;
            }
        };
        let _ = sender.send(Ok(GetCurrentThreadId()));
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        let _ = UnhookWindowsHookEx(hook);
    });
    let thread = started
        .recv()?
        .context("Windows does not report mouse clicks")?;
    Ok(Listener { thread })
}

unsafe extern "system" fn report(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let button = match wparam.0 as u32 {
        WM_LBUTTONDOWN => Some(Button::LeftDown),
        WM_LBUTTONUP => Some(Button::LeftUp),
        WM_RBUTTONDOWN | WM_MBUTTONDOWN => Some(Button::OtherDown),
        _ => None,
    };
    if code >= 0
        && let Some(button) = button
    {
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        HANDLER.with_borrow_mut(|handler| {
            if let Some(handler) = handler {
                handler(Press {
                    button,
                    at: event.pt,
                    time: event.time,
                });
            }
        });
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
