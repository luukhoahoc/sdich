//! What sdich needs from the desktop. Hyprland on Linux is the only one so far.

pub mod placement;

#[cfg(target_os = "linux")]
pub mod capture;
#[cfg(target_os = "linux")]
pub mod clipboard;
#[cfg(target_os = "linux")]
pub mod hyprland;
#[cfg(target_os = "linux")]
pub mod replace;
#[cfg(target_os = "linux")]
pub mod watch;
#[cfg(windows)]
pub mod windows;

/// A position in the space all monitors share, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Monitor {
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveWindow {
    pub address: String,
    pub class: String,
    pub tagged_terminal: bool,
}

impl ActiveWindow {
    pub fn is_terminal(&self, classes: &[String]) -> bool {
        self.tagged_terminal
            || classes
                .iter()
                .any(|class| class.eq_ignore_ascii_case(&self.class))
    }
}
