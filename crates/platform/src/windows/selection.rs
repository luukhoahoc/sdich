//! The text selected in the app that has focus. Windows keeps no list of selections, so the app is
//! asked through its accessibility interface. Only when that gives nothing is the text copied.

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use anyhow::Result;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
    UIA_TextPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::Interface;

use super::{clipboard, input};
use crate::Selection;
use crate::copying::{self, Source, TIMES, Watch};

/// An app that hangs must not hang sdich.
const ANSWER_TIME: Duration = Duration::from_millis(800);
/// A browser describes its page only after somebody asked for the first time.
const SECOND_TRY: Duration = Duration::from_millis(80);
/// The selection can belong to a parent of the element with focus.
const PARENTS: usize = 6;

/// `may_copy` must be false for a terminal: Ctrl+C stops the program that runs there.
pub fn read(may_copy: bool) -> Result<Selection> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(ask());
    });
    match receiver.recv_timeout(ANSWER_TIME) {
        Ok(Ok(Selection::Nothing)) | Ok(Err(_)) | Err(_) if may_copy => copy(),
        Ok(Ok(selection)) => Ok(selection),
        _ => Ok(Selection::Nothing),
    }
}

fn ask() -> Result<Selection> {
    unsafe {
        // Ends with the thread.
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let automation: IUIAutomation2 =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        let limit = ANSWER_TIME.as_millis() as u32;
        automation.SetConnectionTimeout(limit)?;
        automation.SetTransactionTimeout(limit)?;
        match ask_focused(&automation) {
            Ok(Selection::Nothing) | Err(_) => {
                std::thread::sleep(SECOND_TRY);
                ask_focused(&automation)
            }
            found => found,
        }
    }
}

fn ask_focused(automation: &IUIAutomation2) -> Result<Selection> {
    unsafe {
        let mut element = automation.GetFocusedElement()?;
        if element.CurrentIsPassword()?.as_bool() {
            return Ok(Selection::Password);
        }
        let parents = automation.ControlViewWalker()?;
        for _ in 0..PARENTS {
            if let Some(text) = selected_in(&element) {
                return Ok(Selection::Told(text));
            }
            match parents.GetParentElement(&element) {
                Ok(parent) => element = parent,
                Err(_) => break,
            }
        }
    }
    Ok(Selection::Nothing)
}

fn selected_in(element: &IUIAutomationElement) -> Option<String> {
    let mut text = String::new();
    unsafe {
        let pattern: IUIAutomationTextPattern = element
            .GetCurrentPattern(UIA_TextPatternId)
            .ok()?
            .cast()
            .ok()?;
        let ranges = pattern.GetSelection().ok()?;
        for index in 0..ranges.Length().ok()? {
            text += &ranges.GetElement(index).ok()?.GetText(-1).ok()?.to_string();
        }
    }
    // Word and others end a line with a single carriage return.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    (!text.trim().is_empty()).then_some(text)
}

/// The app in front, by the number of its process.
struct App(u32);

impl Source for App {
    type Saved = clipboard::Saved;

    fn version(&self) -> i64 {
        clipboard::version().into()
    }

    fn exchange(&self, saved: &clipboard::Saved, only_from_app: bool) -> Result<Option<String>> {
        clipboard::exchange(saved, only_from_app.then_some(self.0))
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
        clipboard::owner() == Some(self.0)
    }

    fn user_can_copy(&self) -> bool {
        input::user_can_copy()
    }
}

/// Presses Ctrl+C and gives the clipboard its old content back.
pub fn copy() -> Result<Selection> {
    static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
    let app = App(super::process_of(unsafe { GetForegroundWindow() }));
    let text = copying::copy(app, &TIMES, &WATCH)?;
    Ok(text.map_or(Selection::Nothing, Selection::Copied))
}
