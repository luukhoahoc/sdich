//! The icon in the system tray or the menu bar, and notifications.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, target_os = "macos"))]
mod native;

#[cfg(any(windows, target_os = "macos"))]
pub use self::native::{Tray, notify};
#[cfg(target_os = "linux")]
pub use linux::{Tray, notify};
