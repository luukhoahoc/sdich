//! Hotkeys that KDE keeps. Its System Settings show them too, below "sdich".

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, Result};
use sdich_core::ipc::Request;
use sdich_core::paths;
use sdich_core::translator::Translator;
use sdich_platform::plasma::{Action, Owner, Plasma};

use super::linux::COMMANDS;
use super::{Hotkeys, name, refused, split};
use crate::text::tr;

/// The keys at first. They are the ones of the setup file for Hyprland, but KDE shows the desktop
/// with Super + D.
const FIRST: [&str; 5] = [
    "SUPER + SHIFT + D",
    "SUPER + ALT + D",
    "SUPER + Y",
    "SUPER + ALT + T",
    "SUPER + ALT + E",
];
/// Modifiers as `split` counts them, and as Qt does.
const MODIFIERS: [(&str, u32, i32); 4] = [
    ("SUPER", 64, 0x1000_0000),
    ("CTRL", 4, 0x0400_0000),
    ("ALT", 8, 0x0800_0000),
    ("SHIFT", 1, 0x0200_0000),
];
/// Qt's number of F1. The others follow.
const F1: i32 = 0x0100_0030;
const AUTOSTART: &str = "sdich.desktop";

/// Qt's number for `SUPER + D`. `None` for a key that the settings do not offer.
fn to_qt(keys: &str) -> Option<i32> {
    let (modifiers, key) = split(keys)?;
    let key = match key.strip_prefix('F').and_then(|key| key.parse().ok()) {
        Some(number @ 1..=35) => F1 + number - 1,
        _ => match key.as_bytes() {
            [key] if key.is_ascii_graphic() => i32::from(*key),
            _ => return None,
        },
    };
    let bits = MODIFIERS
        .iter()
        .filter(|(_, own, _)| modifiers & own != 0)
        .map(|(_, _, bit)| bit);
    Some(bits.fold(key, |all, bit| all | bit))
}

fn from_qt(keys: i32) -> String {
    let mut parts: Vec<String> = MODIFIERS
        .iter()
        .filter(|(_, _, bit)| keys & bit != 0)
        .map(|(name, ..)| (*name).into())
        .collect();
    let key = MODIFIERS.iter().fold(keys, |key, (_, _, bit)| key & !bit);
    parts.push(match u8::try_from(key) {
        Ok(key) if key.is_ascii_graphic() => char::from(key).into(),
        _ if (F1..F1 + 35).contains(&key) => format!("F{}", key - F1 + 1),
        _ => tr("another key", "phím khác").into(),
    });
    parts.join(" + ")
}

fn request(command: &str) -> Option<Request> {
    Some(match command {
        "selection" => Request::Selection,
        "replace" => Request::Replace,
        "input" => Request::Input,
        "ocr" => Request::Ocr,
        "smart" => Request::Smart { on: None },
        _ => return None,
    })
}

fn action(command: &str) -> Action<'_> {
    Action {
        command,
        name: name(command),
    }
}

fn describe(owner: &Owner) -> String {
    format!("{} ({})", owner.action, owner.program)
}

fn failed(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[derive(Clone)]
pub struct Keys {
    desktop: Plasma,
    translator: Arc<Translator>,
}

impl Keys {
    pub fn new(
        desktop: Plasma,
        translator: Arc<Translator>,
        asked: async_channel::Sender<Request>,
    ) -> Self {
        // Without it `register` fails too, and that one tells the user.
        let _ = desktop.listen(move |command| {
            if let Some(request) = request(command) {
                let _ = asked.send_blocking(request);
            }
        });
        Self {
            desktop,
            translator,
        }
    }

    /// Makes the keys work. A key that belongs to somebody else stays there, and the error names it.
    pub fn register(&self) -> Result<(), String> {
        if self.translator.config().autostart {
            // A file that is there may say that KDE must not start sdich.
            let _ = autostart_file().filter(|file| !file.exists()).map(write);
        }
        let mut taken = Vec::new();
        for (command, keys) in COMMANDS.into_iter().zip(FIRST) {
            let action = action(command);
            let mut first = to_qt(keys).unwrap_or_default();
            if !self.desktop.knows(action).map_err(failed)?
                && let Some(owner) = self.desktop.owner(first).map_err(failed)?
            {
                taken.push(format!("{keys}: {}", describe(&owner)));
                first = 0;
            }
            self.desktop.register(action, first).map_err(failed)?;
        }
        if taken.is_empty() {
            return Ok(());
        }
        let used = tr(
            "Used by another program. Pick others in the settings",
            "Chương trình khác đang dùng. Chọn phím khác trong cài đặt",
        );
        Err(format!("{used}: {}", taken.join(", ")))
    }

    pub fn read(&self) -> Hotkeys {
        let of = |command| self.desktop.shortcut(action(command)).ok().flatten();
        Hotkeys(
            COMMANDS
                .into_iter()
                .filter_map(|command| Some((from_qt(of(command)?), command)))
                .collect(),
        )
    }

    pub fn change(&self, command: &str, keys: &str) -> Result<(), String> {
        let wanted = split(keys).ok_or_else(|| keys.to_string())?;
        let key = to_qt(keys).ok_or_else(|| keys.to_string())?;
        if let Some(other) = self.read().other_owner(&wanted, command) {
            return Err(refused(keys, name(other)));
        }
        if let Some(owner) = self.desktop.owner(key).map_err(failed)? {
            return Err(refused(keys, &describe(&owner)));
        }
        if self
            .desktop
            .set_shortcut(action(command), key)
            .map_err(failed)?
        {
            return Ok(());
        }
        Err(refused(
            keys,
            tr("another program", "một chương trình khác"),
        ))
    }

    pub fn follow_session(&self, on: bool) -> Result<(), String> {
        let done = match autostart_file() {
            None => Err(anyhow::anyhow!("HOME is not set")),
            Some(file) if on => write(file),
            Some(file) => match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            },
        };
        done.map_err(failed)
    }
}

fn autostart_file() -> Option<PathBuf> {
    Some(paths::autostart_dir()?.join(AUTOSTART))
}

fn write(file: PathBuf) -> Result<()> {
    let program = std::env::current_exe()?.with_file_name("sdich");
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&file, autostart(&program))
        .with_context(|| format!("cannot write {}", file.display()))
}

/// What KDE runs at the start of the session.
fn autostart(program: &Path) -> String {
    let mut path = String::new();
    for letter in program.to_string_lossy().chars() {
        match letter {
            '"' | '`' | '$' => path.extend(["\\\\", &letter.to_string()]),
            '\\' => path.push_str(r"\\\\"),
            '%' => path.push_str("%%"),
            _ => path.push(letter),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=sdich\nIcon=sdich\nExec=\"{path}\" start --session\n\
         OnlyShowIn=KDE;\nX-KDE-autostart-phase=2\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::linux::MODIFIERS as OFFERED;
    use super::*;

    #[test]
    fn the_first_keys_can_be_picked_in_the_settings() {
        for keys in FIRST {
            let (modifiers, _) = split(keys).unwrap();
            assert!(OFFERED.iter().any(|(_, bits)| *bits == modifiers));
            assert_eq!(from_qt(to_qt(keys).unwrap()), keys);
        }
    }

    #[test]
    fn keys_have_the_numbers_of_qt() {
        // What KDE has for "Peek at Desktop".
        assert_eq!(to_qt("SUPER + D"), Some(268_435_524));
        assert_eq!(to_qt("CTRL + ALT + F12"), Some(0x0D00_003B));
        assert_eq!(from_qt(0x0D00_003B), "CTRL + ALT + F12");
        assert_eq!(to_qt("SUPER + slash"), None);
        // Space, which a person can pick in the settings of KDE.
        assert_eq!(from_qt(0x1000_0020), "SUPER + another key");
    }

    #[test]
    fn a_path_is_quoted_for_the_start_of_the_session() {
        let text = autostart(Path::new("/opt/my $apps/100%/sdich"));
        assert!(text.contains("Exec=\"/opt/my \\\\$apps/100%%/sdich\" start --session\n"));
    }
}
