//! The icon in the system tray, and notifications.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use self::windows::{Tray, notify};
#[cfg(target_os = "linux")]
pub use linux::{Tray, notify};
