//! Tells when text may have been selected with the mouse. macOS does not report selections of every
//! app, so this looks for a drag, a double click or a click with Shift. It never reads the text.

use objc2_app_kit::NSCursor;

use super::mouse::{self, Button, Listener, Press};
use crate::{Change, Point};

/// A shorter move is a click with an unsteady hand.
const DRAG: f32 = 4.0;

/// Watches until it is dropped. Without the monitor there are no icons, but the hotkeys still work.
pub struct Watcher {
    _listener: Option<Listener>,
}

struct Down {
    at: Point,
    over_text: bool,
    /// Shift or a second click, which select without a drag.
    selects: bool,
}

fn is_near(one: Point, other: Point) -> bool {
    (one.x - other.x).abs() < DRAG && (one.y - other.y).abs() < DRAG
}

/// Whether the pointer has the shape that apps give it over text. A later macOS may stop telling,
/// and then only apps that tell their selection get an icon.
#[allow(deprecated)]
fn is_over_text() -> bool {
    let Some(cursor) = NSCursor::currentSystemCursor() else {
        return false;
    };
    let text = NSCursor::IBeamCursor();
    cursor.hotSpot() == text.hotSpot() && cursor.image().size() == text.image().size()
}

/// Calls `changed` after every press and every possible selection outside the windows of sdich.
/// Call it on the main thread.
pub fn start(changed: impl Fn(Change) + Send + 'static) -> Watcher {
    let mut down: Option<Down> = None;
    let listener = mouse::listen(move |press: Press| match press.button {
        Button::LeftUp => {
            let Some(down) = down.take() else {
                return;
            };
            if down.selects || !is_near(down.at, press.at) {
                changed(Change::Selected {
                    // An app can be late with the shape at the start of a quick drag.
                    over_text: down.over_text || is_over_text(),
                });
            }
        }
        // A click on an icon must not take the icon away.
        _ if press.own.is_some() => down = None,
        Button::OtherDown => changed(Change::Gone),
        Button::LeftDown => {
            changed(Change::Gone);
            down = Some(Down {
                at: press.at,
                over_text: is_over_text(),
                selects: press.clicks > 1 || press.shift,
            });
        }
    });
    Watcher {
        _listener: listener.ok(),
    }
}
