//! Hotkeys that work in every app. macOS reports them on the main thread, so that thread also holds
//! them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use dispatch2::run_on_main;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

struct Held {
    manager: GlobalHotKeyManager,
    keys: HashMap<usize, HotKey>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// The slot of each registered key, by its id.
type Slots = Arc<Mutex<HashMap<u32, usize>>>;

pub struct Hotkeys {
    slots: Slots,
}

/// The bits that the settings use for all systems: Shift 1, Ctrl 4, Alt 8, Super 64. Alt is Option
/// and Super is Command here.
fn modifiers(bits: u32) -> Modifiers {
    [
        (1, Modifiers::SHIFT),
        (4, Modifiers::CONTROL),
        (8, Modifiers::ALT),
        (64, Modifiers::META),
    ]
    .into_iter()
    .filter(|(bit, _)| bits & bit != 0)
    .fold(Modifiers::empty(), |all, (_, modifier)| all | modifier)
}

/// The key for a letter or for `F1` to `F12`.
fn code(key: &str) -> Option<Code> {
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    const FUNCTIONS: [Code; 12] = [
        Code::F1,
        Code::F2,
        Code::F3,
        Code::F4,
        Code::F5,
        Code::F6,
        Code::F7,
        Code::F8,
        Code::F9,
        Code::F10,
        Code::F11,
        Code::F12,
    ];
    if let [letter @ b'A'..=b'Z'] = key.as_bytes() {
        return Some(LETTERS[usize::from(letter - b'A')]);
    }
    let number: usize = key.strip_prefix('F')?.parse().ok()?;
    FUNCTIONS.get(number.checked_sub(1)?).copied()
}

impl Hotkeys {
    /// Calls `pressed` with the slot of a hotkey. It listens until the process ends.
    pub fn listen(pressed: impl Fn(usize) + Send + Sync + 'static) -> Result<Self> {
        run_on_main(|_| {
            let manager = GlobalHotKeyManager::new()?;
            HELD.set(Some(Held {
                manager,
                keys: HashMap::new(),
            }));
            anyhow::Ok(())
        })?;
        let slots = Slots::default();
        let known = slots.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let slot = known.lock().unwrap().get(&event.id).copied();
            if let Some(slot) = slot
                && event.state == HotKeyState::Pressed
            {
                pressed(slot);
            }
        }));
        Ok(Self { slots })
    }

    /// Gives `slot` other keys. False when another program holds them, and the old ones stay then.
    pub fn bind(&self, slot: usize, bits: u32, key: &str) -> Result<bool> {
        let code = code(key).with_context(|| format!("{key} cannot be a hotkey"))?;
        let wanted = HotKey::new(Some(modifiers(bits)), code);
        run_on_main(|_| {
            HELD.with_borrow_mut(|held| {
                let held = held.as_mut().context("no hotkeys")?;
                if held.keys.get(&slot) == Some(&wanted) {
                    return Ok(true);
                }
                if held.manager.register(wanted).is_err() {
                    return Ok(false);
                }
                let mut slots = self.slots.lock().unwrap();
                if let Some(old) = held.keys.insert(slot, wanted) {
                    let _ = held.manager.unregister(old);
                    slots.remove(&old.id());
                }
                slots.insert(wanted.id(), slot);
                Ok(true)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_their_codes() {
        assert_eq!(code("A"), Some(Code::KeyA));
        assert_eq!(code("Z"), Some(Code::KeyZ));
        assert_eq!((code("F1"), code("F12")), (Some(Code::F1), Some(Code::F12)));
        assert_eq!((code("F0"), code("F13"), code("a")), (None, None, None));
        assert_eq!(modifiers(12), Modifiers::CONTROL | Modifiers::ALT);
    }
}
