//! The clipboard, with everything the user had in it.

use std::sync::atomic::{AtomicIsize, Ordering};

use anyhow::{Result, bail};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};

/// Clipboard managers do not keep content with this mark. See http://nspasteboard.org.
const PASSING: &str = "org.nspasteboard.TransientType";

/// The version of the last content from sdich.
static OWN: AtomicIsize = AtomicIsize::new(-1);

/// Goes up with every change.
pub fn version() -> isize {
    NSPasteboard::generalPasteboard().changeCount()
}

/// Whether sdich filled the clipboard. macOS does not tell which other app did.
pub fn is_own() -> bool {
    version() == OWN.load(Ordering::Relaxed)
}

fn read_text() -> Option<String> {
    let text =
        NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString })?;
    Some(text.to_string()).filter(|text| !text.trim().is_empty())
}

/// The text on the clipboard. `None` when it holds something else.
pub fn text() -> Result<Option<String>> {
    Ok(read_text())
}

fn write(items: Vec<Retained<NSPasteboardItem>>) -> Result<()> {
    let clipboard = NSPasteboard::generalPasteboard();
    // Writing to a cleared clipboard does not change its version again.
    OWN.store(clipboard.clearContents(), Ordering::Relaxed);
    if items.is_empty() {
        return Ok(());
    }
    let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = items
        .into_iter()
        .map(ProtocolObject::from_retained)
        .collect();
    if !clipboard.writeObjects(&NSArray::from_retained_slice(&items)) {
        bail!("the clipboard refused the content");
    }
    Ok(())
}

fn text_item(text: &str) -> Retained<NSPasteboardItem> {
    let item = NSPasteboardItem::new();
    item.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    item
}

pub fn set_text(text: &str) -> Result<()> {
    write(vec![text_item(text)])
}

pub fn set_passing_text(text: &str) -> Result<()> {
    let item = text_item(text);
    item.setData_forType(&NSData::new(), &NSString::from_str(PASSING));
    write(vec![item])
}

/// Every item with all its types.
pub struct Saved(Vec<Vec<(String, Vec<u8>)>>);

pub fn save() -> Result<Saved> {
    let items = NSPasteboard::generalPasteboard().pasteboardItems();
    let items = items.iter().flatten().map(|item| {
        let types = item.types();
        types
            .iter()
            .filter_map(|name| Some((name.to_string(), item.dataForType(&name)?.to_vec())))
            .collect()
    });
    Ok(Saved(items.collect()))
}

pub fn restore(saved: &Saved) -> Result<()> {
    let items = saved.0.iter().map(|types| {
        let item = NSPasteboardItem::new();
        for (name, content) in types {
            item.setData_forType(&NSData::with_bytes(content), &NSString::from_str(name));
        }
        // It is in the history already, from when the user copied it.
        item.setData_forType(&NSData::new(), &NSString::from_str(PASSING));
        item
    });
    write(items.collect())
}

/// Puts `saved` in the place of a text and returns that text. Does nothing without a text, or when
/// something else came in while it was read. macOS cannot lock the clipboard for longer.
pub fn exchange(saved: &Saved) -> Result<Option<String>> {
    let before = version();
    let text = read_text();
    if text.is_none() || version() != before {
        return Ok(None);
    }
    restore(saved)?;
    Ok(text)
}
