//! Keys that sdich presses for the user.

use anyhow::{Context, Result};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGKeyCode,
};

const C: CGKeyCode = 8;
const V: CGKeyCode = 9;

/// Presses Command and a letter. The keys that the user still holds do not count, because the event
/// names its own.
fn with_command(letter: CGKeyCode) -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), letter, down)
            .context("macOS refused the key press")?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}

pub fn copy() -> Result<()> {
    with_command(C)
}

pub fn paste() -> Result<()> {
    with_command(V)
}
