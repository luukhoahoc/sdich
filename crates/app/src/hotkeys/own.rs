//! Hotkeys that sdich registers itself, on Windows and macOS. They are kept in the settings.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use sdich_core::ipc::Request;
use sdich_core::translator::Translator;
use sdich_platform::Desktop;
#[cfg(target_os = "macos")]
use sdich_platform::macos::{hotkeys, session};
#[cfg(windows)]
use sdich_platform::windows::{hotkeys, session};

use super::{Hotkeys, name, refused, split};
use crate::BACKGROUND;
use crate::text::tr;

/// The commands a key can run, with the keys they have at first.
#[cfg(windows)]
const FIRST: [(&str, &str); 4] = [
    ("selection", "CTRL + ALT + D"),
    ("replace", "CTRL + ALT + R"),
    ("input", "CTRL + ALT + T"),
    ("smart", "CTRL + ALT + E"),
];
#[cfg(target_os = "macos")]
const FIRST: [(&str, &str); 4] = [
    ("selection", "CTRL + OPTION + D"),
    ("replace", "CTRL + OPTION + R"),
    ("input", "CTRL + OPTION + T"),
    ("smart", "CTRL + OPTION + E"),
];
pub const COMMANDS: [&str; 4] = [FIRST[0].0, FIRST[1].0, FIRST[2].0, FIRST[3].0];
/// The modifiers the settings offer. Windows keeps most keys with Win for itself.
#[cfg(windows)]
pub const MODIFIERS: [(&str, u32); 5] = [
    ("CTRL + ALT", 12),
    ("CTRL + SHIFT", 5),
    ("ALT + SHIFT", 9),
    ("CTRL + ALT + SHIFT", 13),
    ("WIN + ALT", 72),
];
/// The modifiers the settings offer, with the names on the keys of a Mac.
#[cfg(target_os = "macos")]
pub const MODIFIERS: [(&str, u32); 5] = [
    ("CTRL + OPTION", 12),
    ("CTRL + SHIFT", 5),
    ("OPTION + SHIFT", 9),
    ("CTRL + OPTION + SHIFT", 13),
    ("CMD + OPTION", 72),
];

fn request(command: &str) -> Request {
    match command {
        "selection" => Request::Selection,
        "replace" => Request::Replace,
        "input" => Request::Input,
        _ => Request::Smart { on: None },
    }
}

#[derive(Clone)]
pub struct Keys {
    translator: Arc<Translator>,
    listener: Arc<OnceLock<hotkeys::Hotkeys>>,
}

impl Keys {
    /// Registers the keys. Each press sends its request to `asked`.
    pub fn new(
        _: Desktop,
        translator: Arc<Translator>,
        asked: async_channel::Sender<Request>,
    ) -> Self {
        let listener = OnceLock::new();
        let started = hotkeys::Hotkeys::listen(move |slot| {
            let _ = asked.send_blocking(request(COMMANDS[slot]));
        });
        if let Ok(started) = started {
            let _ = listener.set(started);
        }
        Self {
            translator,
            listener: Arc::new(listener),
        }
    }

    /// The system gives the keys back when sdich ends.
    pub fn start_sdich(&self) -> bool {
        false
    }

    /// Registers all keys. The error names the ones that another program holds.
    pub fn register(&self) -> Result<(), String> {
        // Unlike Windows, macOS has no installer that asks. The app can also have moved since the
        // login item was written.
        #[cfg(target_os = "macos")]
        if self.translator.config().autostart {
            let _ = self.follow_session(true);
        }
        let hotkeys = self.read().unwrap_or_default();
        let taken: Vec<&str> = hotkeys
            .0
            .iter()
            .filter(|(keys, command)| !self.bind(command, keys))
            .map(|(keys, _)| keys.as_str())
            .collect();
        if taken.is_empty() {
            return Ok(());
        }
        let used = tr(
            "Used by another program. Pick others in the settings",
            "Chương trình khác đang dùng. Chọn phím khác trong cài đặt",
        );
        Err(format!("{used}: {}", taken.join(", ")))
    }

    fn bind(&self, command: &str, keys: &str) -> bool {
        let slot = COMMANDS.iter().position(|other| *other == command);
        let (Some(slot), Some((modifiers, key)), Some(listener)) =
            (slot, split(keys), self.listener.get())
        else {
            return false;
        };
        listener.bind(slot, modifiers, &key).unwrap_or(false)
    }

    pub fn read(&self) -> Option<Hotkeys> {
        let mut saved = self.translator.config().hotkeys;
        Some(Hotkeys(
            FIRST
                .into_iter()
                .map(|(command, first)| {
                    let keys = saved.remove(command).unwrap_or_else(|| first.into());
                    (keys, command)
                })
                .collect(),
        ))
    }

    /// Gives `command` other keys. The error is a text for the user.
    pub fn change(&self, command: &str, keys: &str) -> Result<(), String> {
        let hotkeys = self.read().unwrap_or_default();
        let wanted = split(keys).ok_or_else(|| keys.to_string())?;
        if let Some(other) = hotkeys.other_owner(&wanted, command) {
            return Err(refused(keys, name(other)));
        }
        if !self.bind(command, keys) {
            let other = tr("another program", "một chương trình khác");
            return Err(refused(keys, other));
        }
        self.translator
            .update(|config| {
                config.hotkeys.insert(command.into(), keys.into());
            })
            .map_err(|error| format!("{error:#}"))
    }

    /// Starts sdich when the user signs in, or no longer. The error is a text for the user.
    pub fn follow_session(&self, on: bool) -> Result<(), String> {
        std::env::current_exe()
            .map_err(anyhow::Error::from)
            .and_then(|program: PathBuf| session::start_at_login(&program, BACKGROUND, on))
            .map_err(|error| format!("{error:#}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{FIRST, MODIFIERS, split};

    #[test]
    fn the_first_keys_can_be_picked_in_the_settings() {
        for (_, keys) in FIRST {
            let (modifiers, _) = split(keys).unwrap();
            assert!(MODIFIERS.iter().any(|(_, bits)| *bits == modifiers));
        }
        for (name, bits) in MODIFIERS {
            assert_eq!(split(&format!("{name} + D")), Some((bits, "D".into())));
        }
    }
}
