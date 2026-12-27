//! What Windows remembers for the user: the start with the session, and the name on a notification.

use std::path::Path;

use anyhow::{Context, Result};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

const APP: PCWSTR = w!("io.github.luukhoahoc.sdich");
const APP_KEY: PCWSTR = w!("Software\\Classes\\AppUserModelId\\io.github.luukhoahoc.sdich");
const START_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("sdich");

fn write(key: PCWSTR, name: PCWSTR, value: &str) -> Result<()> {
    let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let size = size_of_val(value.as_slice()) as u32;
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            size,
        )
    }
    .ok()
    .context("Windows did not save the setting")
}

/// Starts `program` with `argument` when the user signs in, or no longer does.
pub fn start_with_windows(program: &Path, argument: &str, on: bool) -> Result<()> {
    if on {
        return write(
            START_KEY,
            NAME,
            &format!("\"{}\" {argument}", program.display()),
        );
    }
    let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, START_KEY, NAME) };
    if done == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    done.ok().context("Windows did not save the setting")
}

/// Shows a short message.
pub fn notify(message: &str) -> Result<()> {
    write(APP_KEY, w!("DisplayName"), "sdich")?;
    let content = XmlDocument::new()?;
    content.LoadXml(&HSTRING::from(
        "<toast duration='short'><visual><binding template='ToastGeneric'><text/></binding></visual>\
         <audio silent='true'/></toast>",
    ))?;
    let text = content.CreateTextNode(&HSTRING::from(message))?;
    content
        .SelectSingleNode(&HSTRING::from("//text"))?
        .AppendChild(&text)?;
    let toast = ToastNotification::CreateToastNotification(&content)?;
    let app = unsafe { APP.to_hstring() };
    ToastNotificationManager::CreateToastNotifierWithId(&app)?.Show(&toast)?;
    Ok(())
}
