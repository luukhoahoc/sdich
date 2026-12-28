//! The keys that run sdich. Each system keeps them in its own way: Hyprland in `sdich.lua`, KDE in its
//! own settings, Windows and macOS in the settings of sdich.

#[cfg(target_os = "linux")]
mod hyprland;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, target_os = "macos"))]
mod own;
#[cfg(target_os = "linux")]
mod plasma;

#[cfg(target_os = "linux")]
pub use self::linux::{COMMANDS, Keys, MODIFIERS};
#[cfg(any(windows, target_os = "macos"))]
pub use self::own::{COMMANDS, Keys, MODIFIERS};

use crate::text::tr;

pub fn name(command: &str) -> &'static str {
    match command {
        "selection" => tr("Translate to read", "Dịch để đọc"),
        "replace" => tr("Translate and replace", "Dịch thay thế"),
        "input" => tr("Open the window", "Mở cửa sổ dịch"),
        "ocr" => tr("Translate a screen region", "Dịch vùng màn hình"),
        _ => tr("Smart editing on or off", "Bật tắt chỉnh sửa thông minh"),
    }
}

/// Keys and the command they run, for example `SUPER + D` and `selection`.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Hotkeys(pub Vec<(String, &'static str)>);

impl Hotkeys {
    /// The keys that run `command`.
    pub fn of(&self, command: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(_, other)| *other == command)
            .map(|(keys, _)| keys.as_str())
    }

    /// Another command of sdich that has these keys.
    fn other_owner(&self, wanted: &(u32, String), command: &str) -> Option<&'static str> {
        self.0
            .iter()
            .find(|(keys, other)| *other != command && split(keys).as_ref() == Some(wanted))
            .map(|(_, other)| *other)
    }
}

/// The modifiers and the key of `SUPER + ALT + D`. `None` for keys that are written in another way.
pub fn split(keys: &str) -> Option<(u32, String)> {
    let mut parts: Vec<String> = keys
        .split('+')
        .map(|part| part.trim().to_uppercase())
        .collect();
    let key = parts.pop().filter(|key| !key.is_empty())?;
    let mut mods = 0;
    for part in parts {
        mods |= match part.as_str() {
            "SHIFT" => 1,
            "CTRL" | "CONTROL" => 4,
            "ALT" | "OPTION" => 8,
            "SUPER" | "WIN" | "CMD" => 64,
            _ => return None,
        };
    }
    Some((mods, key))
}

/// Says that `keys` stay as they are, because `action` has the wanted ones.
fn refused(keys: &str, action: &str) -> String {
    let (kept, is_used) = (
        tr("Not changed", "Không đổi"),
        tr("is used by", "đang dùng cho"),
    );
    format!("{kept}. {keys} {is_used}: {action}")
}
