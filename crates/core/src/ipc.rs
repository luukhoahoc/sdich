//! Messages between the command line and the daemon: one JSON line each way.

use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
pub use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
/// Windows has these sockets too. The folder of the user protects the file.
#[cfg(windows)]
pub use uds_windows::{UnixListener, UnixStream};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// Translate the selected text in the popup.
    Selection,
    /// Replace the selected text with its translation.
    Replace,
    /// Open the window to type in.
    Input,
    /// Open the window on the providers tab.
    Providers,
    /// Open the window on the settings tab.
    Settings,
    /// Turn smart editing on or off. Without a value it changes to the other one.
    Smart {
        on: Option<bool>,
    },
    /// Drag a region of the screen and translate the text in it.
    Ocr,
    /// Close the popup.
    Close,
    /// Read the config again.
    Reload,
    Status,
    Quit,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default)]
    pub data: Value,
}

pub fn send(socket: &Path, request: &Request) -> Result<Response> {
    let mut stream = UnixStream::connect(socket).context("the sdich daemon is not running")?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    writeln!(stream, "{}", serde_json::to_string(request)?)?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .context("the sdich daemon did not answer")?;
    serde_json::from_str(&line).context("the sdich daemon sent an unexpected answer")
}
