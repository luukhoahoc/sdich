//! The text selected in the app in front. The app is asked through its accessibility interface. Only
//! when that gives nothing is the text copied.

use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFBoolean, CFString};

use super::accessibility::{element_of, front_app, text_of};
use super::{clipboard, input, is_allowed};
use crate::Selection;

/// A busy app copies late. Text that comes after this time would stay in the clipboard of the user.
const COPY_TIME: Duration = Duration::from_millis(1500);
/// A browser describes its page only after somebody asked for it.
const SECOND_TRY: Duration = Duration::from_millis(80);

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    /// True while any app takes a password.
    fn IsSecureEventInputEnabled() -> u8;
}

pub fn read() -> Result<Selection> {
    if !is_allowed() {
        bail!("macOS does not let sdich read other apps yet");
    }
    match ask() {
        Selection::Nothing => copy(),
        found => Ok(found),
    }
}

fn ask() -> Selection {
    let Some(app) = front_app() else {
        return Selection::Nothing;
    };
    match ask_focused(&app) {
        Selection::Nothing => {
            // Apps made with Electron listen to this.
            let name = CFString::from_static_str("AXManualAccessibility");
            unsafe { app.set_attribute_value(&name, CFBoolean::new(true)) };
            std::thread::sleep(SECOND_TRY);
            ask_focused(&app)
        }
        found => found,
    }
}

fn ask_focused(app: &AXUIElement) -> Selection {
    let Some(element) = element_of(app, "AXFocusedUIElement") else {
        return Selection::Nothing;
    };
    if text_of(&element, "AXSubrole").as_deref() == Some("AXSecureTextField") {
        return Selection::Password;
    }
    match text_of(&element, "AXSelectedText") {
        Some(text) if !text.trim().is_empty() => Selection::Told(text),
        _ => Selection::Nothing,
    }
}

/// Presses Command+C and gives the clipboard its old content back.
pub fn copy() -> Result<Selection> {
    if unsafe { IsSecureEventInputEnabled() } != 0 {
        return Ok(Selection::Password);
    }
    let saved = clipboard::save();
    let before = clipboard::version();
    input::copy()?;
    let deadline = Instant::now() + COPY_TIME;
    while clipboard::version() == before {
        if Instant::now() > deadline {
            return Ok(Selection::Nothing);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // An app empties the clipboard first and fills it a moment later.
    let mut text = clipboard::text();
    while text.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        text = clipboard::text();
    }
    clipboard::restore(saved)?;
    Ok(text.map_or(Selection::Nothing, Selection::Copied))
}
