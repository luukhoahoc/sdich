//! Pastes a translation over the selection, or refuses when that could hit the wrong place.

use std::time::{Duration, Instant};

use anyhow::Result;

use crate::{ActiveWindow, Desktop, clipboard};

/// How long the app gets to read the clipboard before the old content comes back.
const READ_TIME: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Terminal,
    NoWindow,
    WindowChanged,
    SelectionChanged,
    KeysHeld,
}

/// The selection is trimmed for the translator; its outer spaces go back around the result.
pub fn keep_outer_space(selected: &str, translated: &str) -> String {
    let start = selected.len() - selected.trim_start().len();
    let end = selected.trim_end().len().max(start);
    format!("{}{translated}{}", &selected[..start], &selected[end..])
}

fn has_focus(desktop: &Desktop, window: &ActiveWindow) -> Result<bool> {
    Ok(desktop
        .active_window()?
        .is_some_and(|now| now.address == window.address))
}

/// Pastes `translated` when the same window still has focus and the same text is still selected.
/// Never presses Enter, and must not be used in a terminal. The clipboard gets its old content back.
pub fn paste_over(
    desktop: &Desktop,
    window: &ActiveWindow,
    selected: &str,
    translated: &str,
) -> Result<std::result::Result<(), Refusal>> {
    // Before the checks, because the user can go to another window in the meantime.
    if !desktop.wait_for_release()? {
        return Ok(Err(Refusal::KeysHeld));
    }
    if !has_focus(desktop, window)? {
        return Ok(Err(Refusal::WindowChanged));
    }
    if desktop.selection(true)?.text().as_deref() != Some(selected) {
        return Ok(Err(Refusal::SelectionChanged));
    }
    let text = keep_outer_space(selected, translated);
    let saved = clipboard::save()?;
    let outcome = paste_through_clipboard(desktop, window, &text);
    // Runs after a failure too. Something copied in the meantime belongs to the user and stays.
    let still_ours = clipboard::text().map_or(true, |now| now.as_deref() == Some(text.as_str()));
    if still_ours {
        clipboard::restore(&saved)?;
    }
    outcome
}

fn paste_through_clipboard(
    desktop: &Desktop,
    window: &ActiveWindow,
    text: &str,
) -> Result<std::result::Result<(), Refusal>> {
    clipboard::set_passing_text(text)?;
    let deadline = Instant::now() + Duration::from_millis(500);
    while clipboard::text()?.as_deref() != Some(text) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    // Checked again as late as possible: saving the clipboard took time.
    if !has_focus(desktop, window)? {
        return Ok(Err(Refusal::WindowChanged));
    }
    desktop.paste()?;
    std::thread::sleep(READ_TIME);
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_space_survives_a_replacement() {
        assert_eq!(keep_outer_space(" xin chào\n", "hello"), " hello\n");
        assert_eq!(keep_outer_space("xin chào", "hello"), "hello");
        assert_eq!(keep_outer_space("  ", "x"), "  x");
    }

    #[test]
    fn terminals_are_known_by_class_or_tag() {
        let classes = vec!["kitty".to_string()];
        let window = |class: &str, tagged_terminal| ActiveWindow {
            address: "0x1".into(),
            class: class.into(),
            tagged_terminal,
        };
        assert!(window("Kitty", false).is_terminal(&classes));
        assert!(window("unknown", true).is_terminal(&classes));
        assert!(!window("google-chrome", false).is_terminal(&classes));
    }
}
