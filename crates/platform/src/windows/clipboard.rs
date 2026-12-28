//! The clipboard, with everything the user had in it.

use std::time::Duration;

use anyhow::{Context, Result};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::{PCWSTR, w};

const TEXT: u32 = 13;
/// Formats that are not a block of memory: bitmap, metafile, palette, owner display, enhanced
/// metafile. Windows makes a bitmap again from the CF_DIB that comes with it.
const NOT_MEMORY: [u32; 5] = [2, 3, 9, 0x80, 14];

struct Open;

impl Open {
    /// Another program can hold the clipboard for a moment.
    fn new() -> Result<Self> {
        let mut result = unsafe { OpenClipboard(None) };
        for _ in 0..20 {
            if result.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            result = unsafe { OpenClipboard(None) };
        }
        result.context("another program holds the clipboard")?;
        Ok(Self)
    }

    fn read(&self, format: u32) -> Option<Vec<u8>> {
        unsafe {
            let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
            let start = GlobalLock(memory);
            if start.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(start.cast::<u8>(), GlobalSize(memory)).to_vec();
            let _ = GlobalUnlock(memory);
            Some(bytes)
        }
    }

    fn write(&self, format: u32, content: &[u8]) -> Result<()> {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, content.len().max(1))?;
            let start = GlobalLock(memory);
            if !start.is_null() {
                std::ptr::copy_nonoverlapping(content.as_ptr(), start.cast(), content.len());
                let _ = GlobalUnlock(memory);
            }
            // From here on the memory belongs to Windows, unless it refused.
            if let Err(error) = SetClipboardData(format, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(memory));
                return Err(error).context("the clipboard refused the content");
            }
        }
        Ok(())
    }

    fn text(&self) -> Option<String> {
        let units: Vec<u16> = self
            .read(TEXT)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect();
        let text = String::from_utf16_lossy(&units).replace("\r\n", "\n");
        Some(text).filter(|text| !text.trim().is_empty())
    }

    fn set_text(&self, text: &str) -> Result<()> {
        // Windows apps expect both characters at the end of a line.
        let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
        let bytes: Vec<u8> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        unsafe { EmptyClipboard()? };
        self.write(TEXT, &bytes)
    }

    fn restore(&self, saved: &Saved) -> Result<()> {
        unsafe { EmptyClipboard()? };
        for (format, content) in &saved.0 {
            self.write(*format, content)?;
        }
        if saved.0.is_empty() {
            return Ok(());
        }
        // It is in the history already, from when the user copied it.
        self.mark_passing()
    }

    /// Asks clipboard managers and the history of Windows not to keep the content.
    fn mark_passing(&self) -> Result<()> {
        for name in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ] {
            self.write(format_named(name), &0u32.to_le_bytes())?;
        }
        Ok(())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn format_named(name: PCWSTR) -> u32 {
    unsafe { RegisterClipboardFormatW(name) }
}

/// Goes up with every change.
pub fn version() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// The process that filled the clipboard, unless it hides that.
pub fn owner() -> Option<u32> {
    unsafe { GetClipboardOwner() }.ok().map(super::process_of)
}

pub fn text() -> Result<Option<String>> {
    Ok(Open::new()?.text())
}

pub fn set_text(text: &str) -> Result<()> {
    Open::new()?.set_text(text)
}

pub fn set_passing_text(text: &str) -> Result<()> {
    let clipboard = Open::new()?;
    clipboard.set_text(text)?;
    clipboard.mark_passing()
}

/// Every format, in the order its program chose.
pub struct Saved(Vec<(u32, Vec<u8>)>);

pub fn save() -> Result<Saved> {
    let clipboard = Open::new()?;
    let mut formats = Vec::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if !NOT_MEMORY.contains(&format)
            && let Some(content) = clipboard.read(format)
        {
            formats.push((format, content));
        }
    }
    Ok(Saved(formats))
}

pub fn restore(saved: &Saved) -> Result<()> {
    Open::new()?.restore(saved)
}

/// Puts `saved` in the place of a text and returns that text. No other program can use the clipboard
/// meanwhile. Does nothing without a text, or when it is not from the process `from`.
pub fn exchange(saved: &Saved, from: Option<u32>) -> Result<Option<String>> {
    let clipboard = Open::new()?;
    if from.is_some() && owner() != from {
        return Ok(None);
    }
    let text = clipboard.text();
    if text.is_some() {
        clipboard.restore(saved)?;
    }
    Ok(text)
}
