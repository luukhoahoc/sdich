//! The hotkeys of the desktop that runs.

use std::sync::Arc;

use sdich_core::ipc::Request;
use sdich_core::translator::Translator;
use sdich_platform::Desktop;

use super::{Hotkeys, hyprland, plasma};

/// The commands a key can run, in the order of the settings.
pub const COMMANDS: [&str; 5] = ["selection", "replace", "input", "ocr", "smart"];
/// The modifiers the settings offer, with Hyprland's bits for them.
pub const MODIFIERS: [(&str, u32); 5] = [
    ("SUPER", 64),
    ("SUPER + ALT", 72),
    ("SUPER + CTRL", 68),
    ("SUPER + SHIFT", 65),
    ("CTRL + ALT", 12),
];

#[derive(Clone)]
pub enum Keys {
    Hyprland(hyprland::Keys),
    Plasma(plasma::Keys),
}

impl Keys {
    /// Hyprland runs the command line for a key. A key of KDE sends its request to `asked`.
    pub fn new(
        desktop: Desktop,
        translator: Arc<Translator>,
        asked: async_channel::Sender<Request>,
    ) -> Self {
        match desktop {
            Desktop::Hyprland(hyprland) => Self::Hyprland(hyprland::Keys::new(hyprland)),
            Desktop::Plasma(plasma) => Self::Plasma(plasma::Keys::new(plasma, translator, asked)),
        }
    }

    /// Whether a hotkey starts sdich when it does not run.
    pub fn start_sdich(&self) -> bool {
        matches!(self, Self::Hyprland(_))
    }

    /// The error is a text for the user.
    pub fn register(&self) -> Result<(), String> {
        match self {
            // Hyprland holds the keys already.
            Self::Hyprland(_) => Ok(()),
            Self::Plasma(keys) => keys.register(),
        }
    }

    /// `None` without a setup file.
    pub fn read(&self) -> Option<Hotkeys> {
        match self {
            Self::Hyprland(keys) => keys.read(),
            Self::Plasma(keys) => Some(keys.read()),
        }
    }

    /// Gives `command` other keys. The error is a text for the user.
    pub fn change(&self, command: &str, keys: &str) -> Result<(), String> {
        match self {
            Self::Hyprland(own) => own.change(command, keys),
            Self::Plasma(own) => own.change(command, keys),
        }
    }

    /// Starts sdich with the session, or no longer. The error is a text for the user.
    pub fn follow_session(&self, on: bool) -> Result<(), String> {
        match self {
            Self::Hyprland(keys) => keys.follow_session(on),
            Self::Plasma(keys) => keys.follow_session(on),
        }
    }
}
