//! macOS, through its own functions. Reading other apps and pressing keys needs the Accessibility
//! permission of the user.

#![allow(unsafe_code)]

pub mod accessibility;
pub mod clipboard;
pub mod input;
pub mod selection;

use std::ffi::c_void;

use anyhow::{Context, Result};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSPanel, NSView, NSWorkspace};
use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_core_graphics::CGEvent;

use crate::{ActiveWindow, Point};

/// The pointer, from the top left corner of the main screen.
pub fn pointer() -> Result<Point> {
    let event = CGEvent::new(None).context("macOS did not tell the pointer")?;
    let location = CGEvent::location(Some(&event));
    Ok(Point {
        x: location.x as f32,
        y: location.y as f32,
    })
}

/// The app in front. Its address is the number of its process, its class the bundle id, such as
/// `com.google.Chrome`.
pub fn active_window() -> Option<ActiveWindow> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(ActiveWindow {
        address: app.processIdentifier().to_string(),
        class: app
            .bundleIdentifier()
            .map(|id| id.to_string())
            .unwrap_or_default(),
        tagged_terminal: false,
    })
}

/// Whether the user lets sdich read other apps and press keys.
pub fn is_allowed() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Shows the question of macOS, with its button to the right settings page.
pub fn ask_permission() -> bool {
    let prompt = CFString::from_static_str("AXTrustedCheckOptionPrompt");
    let options = CFDictionary::from_slices(&[&*prompt], &[CFBoolean::new(true)]);
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

/// Lets the user click in the popup while the app behind it keeps the keyboard. `view` is the
/// `NSView` of a GPUI popup, which is a panel. Call it on the main thread.
pub fn keep_inactive(view: *mut c_void) -> Result<()> {
    let _main = MainThreadMarker::new().context("not on the main thread")?;
    let view = unsafe { view.cast::<NSView>().as_ref() }.context("the popup has no view")?;
    let window = view.window().context("the popup has no window")?;
    let panel = window
        .downcast::<NSPanel>()
        .ok()
        .context("the popup is not a panel")?;
    panel.setBecomesKeyOnlyIfNeeded(true);
    // sdich is never the active app, and its popup must show anyway.
    panel.setHidesOnDeactivate(false);
    Ok(())
}
