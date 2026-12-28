//! A picture of a screen region the user drags, through `slurp` and `grim`, or through Spectacle.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result, bail};

/// A picture that is deleted when it goes out of scope.
pub struct Picture(PathBuf);

impl Picture {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A second region can be taken while the first one is still being read.
static COUNT: AtomicU32 = AtomicU32::new(0);

/// The runtime directory is private to the user and lives in memory.
fn new_picture() -> Result<Picture> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let name = format!(
        "sdich-region-{}-{}.png",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    );
    Ok(Picture(PathBuf::from(runtime).join(name)))
}

/// KWin lets only KDE's own program take pictures without a question. It needs Enter after the drag.
pub fn with_spectacle() -> Result<Option<Picture>> {
    let picture = new_picture()?;
    Command::new("spectacle")
        .args(["--region", "--background", "--nonotify", "--output"])
        .arg(picture.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("spectacle is missing")?;
    // It ends without a file when the user cancels.
    Ok(picture.path().exists().then_some(picture))
}

/// `None` when the user cancels the selection with Escape.
pub fn with_slurp() -> Result<Option<Picture>> {
    let output = Command::new("slurp")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .context("slurp is missing")?;
    if !output.status.success() {
        return Ok(None);
    }
    let geometry = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let picture = new_picture()?;
    let status = Command::new("grim")
        // Screen text is small for an OCR engine that expects 300 dpi scans.
        .args(["-s", "2", "-g", &geometry])
        .arg(picture.path())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("grim is missing")?;
    if !status.success() {
        bail!("grim could not take the picture");
    }
    Ok(Some(picture))
}
