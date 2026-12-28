//! Mouse buttons. macOS gives the clicks in other apps to one monitor and the clicks in sdich to
//! another. Neither needs a permission.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use anyhow::{Context, Result};
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};

use crate::Point;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button {
    LeftDown,
    LeftUp,
    OtherDown,
}

pub struct Press {
    pub button: Button,
    pub at: Point,
    /// 2 for a double click.
    pub clicks: isize,
    pub shift: bool,
    /// The title of the window of sdich that was clicked. `None` for another app.
    pub own: Option<String>,
}

/// Listens until it is dropped.
pub struct Listener(Vec<Retained<AnyObject>>);

impl Drop for Listener {
    fn drop(&mut self) {
        for monitor in &self.0 {
            unsafe { NSEvent::removeMonitor(monitor) };
        }
    }
}

fn press(event: &NSEvent, own: Option<String>) -> Option<Press> {
    let kind = event.r#type();
    let button = if kind == NSEventType::LeftMouseDown {
        Button::LeftDown
    } else if kind == NSEventType::LeftMouseUp {
        Button::LeftUp
    } else {
        Button::OtherDown
    };
    Some(Press {
        button,
        at: super::pointer().ok()?,
        clicks: event.clickCount(),
        shift: event.modifierFlags().contains(NSEventModifierFlags::Shift),
        own,
    })
}

/// Call it on the main thread, where the handler runs too.
pub fn listen(handler: impl FnMut(Press) + 'static) -> Result<Listener> {
    let mtm = MainThreadMarker::new().context("not on the main thread")?;
    let mask = NSEventMask::LeftMouseDown
        | NSEventMask::LeftMouseUp
        | NSEventMask::RightMouseDown
        | NSEventMask::OtherMouseDown;
    let handler = Rc::new(RefCell::new(handler));

    let outside = handler.clone();
    let outside = RcBlock::new(move |event: NonNull<NSEvent>| {
        if let Some(press) = press(unsafe { event.as_ref() }, None) {
            (outside.borrow_mut())(press);
        }
    });
    let inside = RcBlock::new(move |event: NonNull<NSEvent>| {
        let seen = unsafe { event.as_ref() };
        let title = seen.window(mtm).map(|window| window.title().to_string());
        if let Some(press) = press(seen, Some(title.unwrap_or_default())) {
            (handler.borrow_mut())(press);
        }
        // The window still gets its click.
        event.as_ptr()
    });
    let monitors = [
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &outside),
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &inside) },
    ];
    let listener = Listener(monitors.into_iter().flatten().collect());
    anyhow::ensure!(listener.0.len() == 2, "macOS does not report mouse clicks");
    Ok(listener)
}
