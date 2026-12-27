//! Hotkeys that work in every app. Windows reports one to the thread that registered it, so a single
//! thread registers and listens.

use std::collections::HashMap;
use std::sync::{Mutex, mpsc};

use anyhow::{Context, Result};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey, VK_F1,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY,
};

struct Order {
    slot: usize,
    modifiers: HOT_KEY_MODIFIERS,
    key: u32,
    done: mpsc::Sender<bool>,
}

pub struct Hotkeys {
    thread: u32,
    orders: Mutex<mpsc::Sender<Order>>,
}

/// The bits that the settings use for all systems: Shift 1, Ctrl 4, Alt 8, Super 64.
fn modifiers(bits: u32) -> HOT_KEY_MODIFIERS {
    [
        (1, MOD_SHIFT),
        (4, MOD_CONTROL),
        (8, MOD_ALT),
        (64, MOD_WIN),
    ]
    .into_iter()
    .filter(|(bit, _)| bits & bit != 0)
    .fold(MOD_NOREPEAT, |all, (_, modifier)| all | modifier)
}

/// The number Windows has for a letter or for `F1` to `F12`.
fn code(key: &str) -> Option<u32> {
    if let [letter @ b'A'..=b'Z'] = key.as_bytes() {
        return Some((*letter).into());
    }
    let number: u32 = key.strip_prefix('F')?.parse().ok()?;
    (1..=12)
        .contains(&number)
        .then(|| u32::from(VK_F1.0) + number - 1)
}

impl Hotkeys {
    /// Calls `pressed` with the slot of a hotkey. It listens until the process ends.
    pub fn listen(pressed: impl Fn(usize) + Send + 'static) -> Result<Self> {
        let (orders, inbox) = mpsc::channel::<Order>();
        let (sender, started) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut message = MSG::default();
            // Makes the queue that `bind` posts to.
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            let _ = sender.send(GetCurrentThreadId());
            let mut held: HashMap<usize, i32> = HashMap::new();
            let mut next = 0;
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_HOTKEY {
                    let id = message.wParam.0 as i32;
                    if let Some((slot, _)) = held.iter().find(|(_, held)| **held == id) {
                        pressed(*slot);
                    }
                }
                for order in inbox.try_iter() {
                    next += 1;
                    let taken = RegisterHotKey(None, next, order.modifiers, order.key).is_ok();
                    if taken && let Some(old) = held.insert(order.slot, next) {
                        let _ = UnregisterHotKey(None, old);
                    }
                    let _ = order.done.send(taken);
                }
            }
        });
        Ok(Self {
            thread: started.recv()?,
            orders: Mutex::new(orders),
        })
    }

    /// Gives `slot` other keys. False when another program holds them, and the old ones stay then.
    pub fn bind(&self, slot: usize, bits: u32, key: &str) -> Result<bool> {
        let (done, answer) = mpsc::channel();
        let order = Order {
            slot,
            modifiers: modifiers(bits),
            key: code(key).with_context(|| format!("{key} cannot be a hotkey"))?,
            done,
        };
        self.orders.lock().unwrap().send(order)?;
        unsafe { PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0))? };
        Ok(answer.recv()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_codes_of_windows() {
        assert_eq!(code("D"), Some(0x44));
        assert_eq!((code("F1"), code("F12")), (Some(0x70), Some(0x7b)));
        assert_eq!((code("F13"), code("d"), code("")), (None, None, None));
        assert_eq!(modifiers(12), MOD_NOREPEAT | MOD_CONTROL | MOD_ALT);
    }

    #[test]
    fn keys_of_another_owner_are_refused() {
        let one = Hotkeys::listen(|_| {}).unwrap();
        let other = Hotkeys::listen(|_| {}).unwrap();
        assert!(one.bind(0, 13, "F11").unwrap());
        assert!(!other.bind(0, 13, "F11").unwrap());
        // Other keys for the same slot free the old ones.
        assert!(one.bind(0, 13, "F10").unwrap());
        assert!(other.bind(0, 13, "F11").unwrap());
    }
}
