//! Selection and clipboard on Wayland, through the `wl-clipboard` programs.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

fn paste(arguments: &[&str]) -> Result<Option<Vec<u8>>> {
    let output = Command::new("wl-paste")
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .context("wl-paste is missing, install wl-clipboard")?;
    // It exits with 1 when there is nothing to paste.
    Ok(output.status.success().then_some(output.stdout))
}

fn paste_text(arguments: &[&str]) -> Result<Option<String>> {
    let text = paste(arguments)?.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    Ok(text.filter(|text| !text.trim().is_empty()))
}

/// The text selected with the mouse or keyboard in the app that has focus.
pub fn selection() -> Result<Option<String>> {
    paste_text(&["--primary", "--no-newline", "--type", "text"])
}

pub fn text() -> Result<Option<String>> {
    paste_text(&["--no-newline", "--type", "text"])
}

fn copy(arguments: &[&str], content: &[u8]) -> Result<()> {
    // wl-copy stays alive to serve the content, so it must not hold our output streams.
    let mut child = Command::new("wl-copy")
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("wl-copy is missing, install wl-clipboard")?;
    child
        .stdin
        .take()
        .context("wl-copy has no input")?
        .write_all(content)?;
    if !child.wait()?.success() {
        bail!("wl-copy failed");
    }
    Ok(())
}

pub fn set_text(text: &str) -> Result<()> {
    copy(&["--type", "text/plain;charset=utf-8"], text.as_bytes())
}

/// The same, but clipboard managers are asked not to keep it in their history.
pub fn set_passing_text(text: &str) -> Result<()> {
    copy(
        &["--sensitive", "--type", "text/plain;charset=utf-8"],
        text.as_bytes(),
    )
}

/// One clipboard format, enough to put back what the user had.
pub struct Saved(Option<(String, Vec<u8>)>);

/// Keeps text when there is text, otherwise the first format offered, such as an image.
pub fn save() -> Result<Saved> {
    let Some(types) = paste(&["--list-types"])? else {
        return Ok(Saved(None));
    };
    let types = String::from_utf8_lossy(&types).into_owned();
    let types: Vec<&str> = types.lines().filter(|line| line.contains('/')).collect();
    let chosen = types
        .iter()
        .find(|kind| kind.starts_with("text/plain"))
        .or(types.first());
    let Some(kind) = chosen else {
        return Ok(Saved(None));
    };
    let content = paste(&["--no-newline", "--type", kind])?;
    Ok(Saved(content.map(|content| (kind.to_string(), content))))
}

pub fn restore(saved: Saved) -> Result<()> {
    match saved.0 {
        Some((kind, content)) => copy(&["--sensitive", "--type", &kind], &content),
        None => copy(&["--clear"], b""),
    }
}
