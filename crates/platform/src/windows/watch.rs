//! Tells when text may have been selected with the mouse. Windows does not report selections, so
//! this looks for a drag, a double click or a click with Shift. It never reads the text.

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{CURSORINFO, GetCursorInfo, IDC_IBEAM, LoadCursorW};

use super::is_own_window;
use super::mouse::{self, Button, Listener, Press};
use crate::Change;

/// A shorter move is a click with an unsteady hand.
const DRAG: i32 = 5;

/// Watches until it is dropped. Without the hook there are no icons, but the hotkeys still work.
pub struct Watcher {
    _listener: Option<Listener>,
}

struct Down {
    at: POINT,
    time: u32,
    over_text: bool,
    /// Shift or a second click, which select without a drag.
    selects: bool,
}

fn is_near(one: POINT, other: POINT) -> bool {
    (one.x - other.x).abs() < DRAG && (one.y - other.y).abs() < DRAG
}

/// Whether the pointer has the shape that apps give it over text.
fn is_over_text() -> bool {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..CURSORINFO::default()
    };
    unsafe {
        GetCursorInfo(&mut info).is_ok()
            && LoadCursorW(None, IDC_IBEAM).is_ok_and(|text| text == info.hCursor)
    }
}

/// Calls `changed` after every press and every possible selection outside the windows of sdich.
pub fn start(changed: impl Fn(Change) + Send + 'static) -> Watcher {
    let mut last: Option<Down> = None;
    let mut is_down = false;
    let listener = mouse::listen(move |press: Press| match press.button {
        Button::LeftUp => {
            let Some(down) = last.as_ref().filter(|_| is_down) else {
                return;
            };
            is_down = false;
            if down.selects || !is_near(down.at, press.at) {
                changed(Change::Selected {
                    // An app can be late with the shape at the start of a quick drag.
                    over_text: down.over_text || is_over_text(),
                });
            }
        }
        // A click on an icon must not take the icon away.
        _ if is_own_window(press.at) => is_down = false,
        Button::OtherDown => changed(Change::Gone),
        Button::LeftDown => {
            changed(Change::Gone);
            let second = last.as_ref().is_some_and(|last| {
                press.time.wrapping_sub(last.time) <= unsafe { GetDoubleClickTime() }
                    && is_near(last.at, press.at)
            });
            let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0.into()) } < 0;
            is_down = true;
            last = Some(Down {
                at: press.at,
                time: press.time,
                over_text: is_over_text(),
                selects: second || shift,
            });
        }
    });
    Watcher {
        _listener: listener.ok(),
    }
}
