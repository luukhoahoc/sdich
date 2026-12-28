//! Keys that sdich presses for the user.

use anyhow::{Context, Result};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGKeyCode,
    CGMouseButton,
};

const C: CGKeyCode = 8;
const V: CGKeyCode = 9;
const X: CGKeyCode = 7;
const RETURN: CGKeyCode = 36;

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

/// Whether a mouse button or a key is down that can copy something, also from a menu.
pub fn user_can_copy() -> bool {
    let state = CGEventSourceStateID::CombinedSessionState;
    [CGMouseButton::Left, CGMouseButton::Right]
        .into_iter()
        .any(|button| CGEventSource::button_state(state, button))
        || [C, X, RETURN]
            .into_iter()
            .any(|key| CGEventSource::key_state(state, key))
}

pub fn paste() -> Result<()> {
    with_command(V)
}
