//! Keys that sdich presses for the user.

use std::mem::size_of;

use anyhow::{Result, bail};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput,
    VIRTUAL_KEY, VK_C, VK_CONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RMENU, VK_RSHIFT, VK_RWIN,
    VK_V,
};

/// No keyboard has this key. Pressed while Alt or Win is down, it keeps the release from opening a
/// menu.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

fn key(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if [VK_RMENU, VK_LWIN, VK_RWIN].contains(&key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                // Some apps read the position of the key instead of its name.
                wScan: unsafe { MapVirtualKeyW(key.0.into(), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Presses Ctrl and `letter`. The user may still hold the hotkey, so its other keys go up first.
fn with_control(letter: VIRTUAL_KEY) -> Result<()> {
    let held: Vec<_> = [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN]
        .into_iter()
        .filter(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
        .collect();
    let mut inputs = Vec::new();
    if !held.is_empty() {
        inputs.extend([key(NO_KEY, false), key(NO_KEY, true)]);
        inputs.extend(held.into_iter().map(|held| key(held, true)));
    }
    inputs.extend([
        key(VK_CONTROL, false),
        key(letter, false),
        key(letter, true),
        key(VK_CONTROL, true),
    ]);
    // Sent in one piece, so keys of the user cannot come in between.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        bail!("Windows refused the key press");
    }
    Ok(())
}

pub fn copy() -> Result<()> {
    with_control(VK_C)
}

pub fn paste() -> Result<()> {
    with_control(VK_V)
}
