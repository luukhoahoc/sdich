//! The text selected in the app in front. The app is asked through its accessibility interface. Only
//! when that gives nothing is the text copied.

use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Result, bail};
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFBoolean, CFString};

use super::accessibility::{element_of, front_app, text_of};
use super::{clipboard, input, is_allowed};
use crate::Selection;
use crate::copying::{self, Source, TIMES, Watch};

/// A browser describes its page only after somebody asked for it.
const SECOND_TRY: Duration = Duration::from_millis(80);

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    /// True while any app takes a password.
    fn IsSecureEventInputEnabled() -> u8;
}

pub fn read(may_copy: bool) -> Result<Selection> {
    if !is_allowed() {
        bail!("{}", super::NOT_ALLOWED);
    }
    match ask() {
        Selection::Nothing if may_copy => copy(),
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

struct App;

impl Source for App {
    type Saved = clipboard::Saved;

    fn version(&self) -> i64 {
        clipboard::version() as i64
    }

    fn exchange(&self, saved: &clipboard::Saved, only_from_app: bool) -> Result<Option<String>> {
        if only_from_app && !self.is_from_app() {
            return Ok(None);
        }
        clipboard::exchange(saved)
    }

    fn save(&self) -> Result<clipboard::Saved> {
        clipboard::save()
    }

    fn restore(&self, saved: &clipboard::Saved) -> Result<()> {
        clipboard::restore(saved)
    }

    fn press_copy(&self) -> Result<()> {
        input::copy()
    }

    fn is_from_app(&self) -> bool {
        !clipboard::is_own()
    }

    fn user_can_copy(&self) -> bool {
        input::user_can_copy()
    }
}

/// Presses Command+C and gives the clipboard its old content back.
pub fn copy() -> Result<Selection> {
    static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
    if unsafe { IsSecureEventInputEnabled() } != 0 {
        return Ok(Selection::Password);
    }
    let text = copying::copy(App, &TIMES, &WATCH)?;
    Ok(text.map_or(Selection::Nothing, Selection::Copied))
}
