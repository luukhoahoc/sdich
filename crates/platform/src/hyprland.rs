//! Hyprland through its own socket. No `hyprctl` process is started.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::{ActiveWindow, Monitor, Point};

#[derive(Clone)]
pub struct Hyprland {
    socket: PathBuf,
}

/// Presses Ctrl+V on the focused surface. The key goes down and up in two steps, like Omarchy's
/// clipboard binding does: `send_shortcut` can leave the key stuck, and a virtual keyboard would
/// add the SUPER key the user may still hold.
const PASTE: &str = r#"function()
  hl.dispatch(hl.dsp.send_key_state({ mods = "CTRL", key = "V", state = "down" }))
  hl.timer(function()
    hl.dispatch(hl.dsp.send_key_state({ mods = "CTRL", key = "V", state = "up" }))
  end, { timeout = 50, type = "oneshot" })
end"#;

/// The same for a Hyprland that still uses the older config language.
const PASTE_BEFORE_LUA: &str = "sendshortcut CTRL,V,activewindow";

impl Hyprland {
    /// Finds the running instance. The environment wins; without it the newest directory is used,
    /// because a daemon started by a service does not always inherit the signature.
    pub fn discover() -> Result<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
        let base = PathBuf::from(runtime).join("hypr");
        if let Some(signature) = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE") {
            let socket = base.join(signature).join(".socket.sock");
            if socket.exists() {
                return Ok(Self { socket });
            }
        }
        std::fs::read_dir(&base)
            .context("Hyprland is not running")?
            .flatten()
            .map(|entry| entry.path().join(".socket.sock"))
            .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
            .max()
            .map(|(_, socket)| Self { socket })
            .context("Hyprland is not running")
    }

    fn request(&self, message: &str) -> Result<String> {
        let mut stream =
            UnixStream::connect(&self.socket).context("cannot reach Hyprland's socket")?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.write_all(message.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }

    fn json(&self, name: &str) -> Result<Value> {
        serde_json::from_str(&self.request(&format!("j/{name}"))?)
            .with_context(|| format!("unexpected answer to {name}"))
    }

    pub fn pointer(&self) -> Result<Point> {
        let value = self.json("cursorpos")?;
        match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => Ok(Point {
                x: x as f32,
                y: y as f32,
            }),
            _ => bail!("Hyprland gave no pointer position"),
        }
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>> {
        let value = self.json("monitors")?;
        let list = value.as_array().context("Hyprland gave no monitors")?;
        Ok(list.iter().filter_map(parse_monitor).collect())
    }

    /// `None` when no window has focus, for example on an empty workspace.
    pub fn active_window(&self) -> Result<Option<ActiveWindow>> {
        let value = self.json("activewindow")?;
        let Some(address) = value["address"].as_str() else {
            return Ok(None);
        };
        let tags = value["tags"].as_array();
        Ok(Some(ActiveWindow {
            address: address.into(),
            class: value["class"].as_str().unwrap_or_default().into(),
            tagged_terminal: tags
                .into_iter()
                .flatten()
                .filter_map(|tag| tag.as_str())
                // Tags set by a rule end in `*`.
                .any(|tag| tag.trim_end_matches('*') == "terminal"),
        }))
    }

    pub fn paste(&self) -> Result<()> {
        if self.request(&format!("dispatch {PASTE}"))?.trim() == "ok" {
            return Ok(());
        }
        match self
            .request(&format!("dispatch {PASTE_BEFORE_LUA}"))?
            .trim()
        {
            "ok" => Ok(()),
            _ => bail!("Hyprland refused the paste"),
        }
    }
}

fn parse_monitor(value: &Value) -> Option<Monitor> {
    let number = |name: &str| value[name].as_f64().map(|number| number as f32);
    let scale = number("scale")?;
    let (mut width, mut height) = (number("width")? / scale, number("height")? / scale);
    // Odd transforms are the ones rotated by 90 or 270 degrees.
    if value["transform"].as_u64().unwrap_or(0) % 2 == 1 {
        std::mem::swap(&mut width, &mut height);
    }
    Some(Monitor {
        name: value["name"].as_str()?.into(),
        x: number("x")?,
        y: number("y")?,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_size_is_in_logical_pixels() {
        let value = serde_json::json!({
            "name": "DP-1", "x": 1920, "y": 0, "width": 3840, "height": 2160,
            "scale": 1.5, "transform": 1,
        });
        let monitor = parse_monitor(&value).unwrap();
        assert_eq!((monitor.width, monitor.height), (1440.0, 2560.0));
    }
}
