//! The desktops that sdich runs on under Linux.

use anyhow::{Result, bail};

use crate::capture::{self, Picture};
use crate::hyprland::{self, Hyprland};
use crate::plasma::{self, Plasma};
use crate::{ActiveWindow, Monitor, Point, Selection, clipboard};

#[derive(Clone)]
pub enum Desktop {
    Hyprland(Hyprland),
    Plasma(Plasma),
}

/// Watches for clicks until it is dropped.
pub enum ClickWatch {
    Hyprland(hyprland::ClickWatch),
    Plasma(plasma::ClickWatch),
}

impl Desktop {
    /// Plasma first when the session says so: a Hyprland that ended can leave its variables behind.
    pub fn discover() -> Result<Self> {
        if plasma::is_session() {
            return Plasma::discover().map(Self::Plasma);
        }
        if let Ok(hyprland) = Hyprland::discover() {
            return Ok(Self::Hyprland(hyprland));
        }
        match Plasma::discover() {
            Ok(plasma) => Ok(Self::Plasma(plasma)),
            Err(_) => bail!("sdich needs Hyprland or KDE Plasma 6 on Wayland, and none is running"),
        }
    }

    /// The pointer and the monitor it is on.
    pub fn pointer(&self) -> Result<(Point, Monitor)> {
        match self {
            Self::Hyprland(hyprland) => hyprland.pointer(),
            Self::Plasma(plasma) => plasma.pointer(),
        }
    }

    /// Wayland keeps the selected text, so it is never copied.
    pub fn selection(&self, _may_copy: bool) -> Result<Selection> {
        Ok(match clipboard::selection()? {
            Some(text) => Selection::Told(text),
            None => Selection::Nothing,
        })
    }

    /// `None` when no window has focus, for example on an empty workspace.
    pub fn active_window(&self) -> Result<Option<ActiveWindow>> {
        match self {
            Self::Hyprland(hyprland) => hyprland.active_window(),
            Self::Plasma(plasma) => plasma.active_window(),
        }
    }

    /// Hyprland calls `clicked` for every mouse press outside the layer `namespace`. KWin closes the
    /// layer itself instead.
    pub fn watch_clicks_outside(
        &self,
        namespace: &'static str,
        clicked: impl Fn() + Send + 'static,
    ) -> Result<ClickWatch> {
        match self {
            Self::Hyprland(hyprland) => hyprland
                .watch_clicks_outside(namespace, clicked)
                .map(ClickWatch::Hyprland),
            Self::Plasma(plasma) => Ok(ClickWatch::Plasma(plasma.watch_clicks_outside(namespace))),
        }
    }

    /// Waits until a paste is not mixed with the keys that the user holds. Hyprland keeps them apart.
    pub fn wait_for_release(&self) -> Result<bool> {
        match self {
            Self::Hyprland(_) => Ok(true),
            Self::Plasma(plasma) => plasma.wait_for_release(),
        }
    }

    pub fn paste(&self) -> Result<()> {
        match self {
            Self::Hyprland(hyprland) => hyprland.paste(),
            Self::Plasma(plasma) => plasma.paste(),
        }
    }

    /// A picture of a region the user drags. `None` when the user cancels it with Escape.
    pub fn region(&self) -> Result<Option<Picture>> {
        match self {
            Self::Hyprland(_) => capture::with_slurp(),
            Self::Plasma(_) => capture::with_spectacle(),
        }
    }
}
