//! macOS, through its own functions. Reading other apps and pressing keys needs the Accessibility
//! permission of the user.

#![allow(unsafe_code)]

pub mod accessibility;
pub mod clipboard;
pub mod hotkeys;
pub mod input;
mod mouse;
pub mod selection;
pub mod session;
pub mod watch;

use std::ffi::c_void;

use anyhow::{Context, Result};
use dispatch2::run_on_main;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSPanel, NSScreen, NSView, NSWindow, NSWorkspace,
};
use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_core_graphics::CGEvent;
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, ns_string};

use crate::{ActiveWindow, Monitor, Point, Selection};

/// Said when the user has not yet let sdich use the accessibility interface.
pub const NOT_ALLOWED: &str = "macOS does not let sdich read other apps yet";

/// The desktop of macOS. Everything is asked for when it is needed.
#[derive(Clone)]
pub struct Desktop;

/// Watches for clicks until it is dropped.
pub struct ClickWatch {
    _listener: mouse::Listener,
}

impl Desktop {
    pub fn discover() -> Result<Self> {
        Ok(Self)
    }

    /// The pointer and the screen it is on, without the menu bar and the Dock. The name of the
    /// monitor is the number macOS has for the display.
    pub fn pointer(&self) -> Result<(Point, Monitor)> {
        let at = pointer()?;
        let screens = run_on_main(screens);
        let (_, monitor) = screens
            .iter()
            .find(|(whole, _)| whole.contains(at))
            .or(screens.first())
            .context("there is no screen")?;
        // The pointer may be on the Dock or the menu bar.
        let at = Point {
            x: at.x.clamp(monitor.x, monitor.x + monitor.width),
            y: at.y.clamp(monitor.y, monitor.y + monitor.height),
        };
        Ok((at, monitor.clone()))
    }

    pub fn active_window(&self) -> Result<Option<ActiveWindow>> {
        Ok(active_window())
    }

    /// `may_copy` is false for a terminal, and for a look that must not press keys.
    pub fn selection(&self, may_copy: bool) -> Result<Selection> {
        selection::read(may_copy)
    }

    /// `paste` names its own keys, so those that the user holds do not count.
    pub fn wait_for_release(&self) -> Result<bool> {
        Ok(true)
    }

    pub fn paste(&self) -> Result<()> {
        input::paste()
    }

    /// Calls `clicked` for every mouse press outside the window of sdich with this title. Call it on
    /// the main thread.
    pub fn watch_clicks_outside(
        &self,
        title: &'static str,
        clicked: impl Fn() + Send + 'static,
    ) -> Result<ClickWatch> {
        let listener = mouse::listen(move |press| {
            if press.button != mouse::Button::LeftUp && press.own.as_deref() != Some(title) {
                clicked();
            }
        })?;
        Ok(ClickWatch {
            _listener: listener,
        })
    }
}

/// Every screen, as a whole and without the menu bar and the Dock. The main screen is the first.
fn screens(mtm: MainThreadMarker) -> Vec<(Monitor, Monitor)> {
    let screens = NSScreen::screens(mtm);
    // AppKit counts from the bottom of the main screen, the rest of sdich from its top.
    let main = screens
        .iter()
        .next()
        .map_or(0.0, |screen| screen.frame().size.height);
    screens
        .iter()
        .map(|screen| {
            let name = screen
                .deviceDescription()
                .objectForKey(ns_string!("NSScreenNumber"))
                .and_then(|number| number.downcast::<NSNumber>().ok())
                .map_or_else(String::new, |number| number.unsignedIntValue().to_string());
            let monitor = |frame: NSRect| Monitor {
                name: name.clone(),
                x: frame.origin.x as f32,
                y: (main - frame.origin.y - frame.size.height) as f32,
                width: frame.size.width as f32,
                height: frame.size.height as f32,
            };
            (monitor(screen.frame()), monitor(screen.visibleFrame()))
        })
        .collect()
}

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

/// A window of GPUI. It stays valid while this is held, also after it was closed.
pub struct Frame(Retained<NSWindow>);

/// The window of `view`, which is the `NSView` of a GPUI window. Call it on the main thread.
pub fn frame_of(view: *mut c_void) -> Result<Frame> {
    let _main = MainThreadMarker::new().context("not on the main thread")?;
    let view = unsafe { view.cast::<NSView>().as_ref() }.context("the window has no view")?;
    view.window().map(Frame).context("there is no window")
}

impl Frame {
    /// Moves and resizes the window. The position is from the top left corner of the main screen.
    pub fn move_to(&self, x: f32, y: f32, width: f32, height: f32) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(main) = NSScreen::screens(mtm).iter().next() else {
            return;
        };
        let bottom = main.frame().size.height - f64::from(y + height);
        let frame = NSRect::new(
            NSPoint::new(x.into(), bottom),
            NSSize::new(width.into(), height.into()),
        );
        self.0.setFrame_display(frame, true);
    }

    /// Gives the title bar of the window the dark or the light colours of macOS.
    pub fn paint(&self, dark: bool) {
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        self.0
            .setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    }
}

/// Lets the user click in the popup while the app behind it keeps the keyboard. `view` is the
/// `NSView` of a GPUI popup, which is a panel. Call it on the main thread.
pub fn keep_inactive(view: *mut c_void) -> Result<()> {
    let panel = frame_of(view)?
        .0
        .downcast::<NSPanel>()
        .ok()
        .context("the popup is not a panel")?;
    panel.setBecomesKeyOnlyIfNeeded(true);
    // sdich is never the active app, and its popup must show anyway.
    panel.setHidesOnDeactivate(false);
    Ok(())
}
