//! Hyprland through its own socket. No `hyprctl` process is started.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::{ActiveWindow, Monitor, Point, Selection, clipboard};

#[derive(Clone)]
pub struct Hyprland {
    socket: PathBuf,
}

/// A key and what it does.
pub struct Bind {
    /// Hyprland's bits: Shift 1, Ctrl 4, Alt 8, Super 64.
    pub mods: u32,
    pub key: String,
    /// Empty when the config gives none.
    pub description: String,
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

/// Name of the event that Hyprland sends for a click outside.
const CLICK_OUTSIDE: &str = "sdich-click-outside";

/// Reports clicks outside the layer `namespace`. The clicks still reach the window under the
/// pointer, and a held modifier key makes no difference. A new call takes the place of an old one.
///
/// The binds of a daemon that crashed remove themselves at the next click, because there is no such
/// layer then. A timer does it, so no bind is removed while it runs. A layer that is still opening
/// is also missing, so the first seconds do not count.
fn bind_clicks(namespace: &str, id: &str) -> String {
    let unbind = unbind_clicks(id);
    format!(
        r#"if sdich_clicks then for _, bind in ipairs(sdich_clicks.binds) do bind:remove() end end
sdich_clicks = {{ id = "{id}", binds = {{}} }}
local started = os.time()
for _, button in ipairs({{ "mouse:272", "mouse:273", "mouse:274" }}) do
  table.insert(sdich_clicks.binds, hl.bind(button, function()
    local pointer = hl.get_cursor_pos()
    local found = false
    for _, layer in ipairs(hl.get_layers()) do
      if layer.namespace == "{namespace}" then
        found = true
        if pointer and (pointer.x < layer.x or pointer.x >= layer.x + layer.w
            or pointer.y < layer.y or pointer.y >= layer.y + layer.h) then
          hl.dispatch(hl.dsp.event("{CLICK_OUTSIDE} {id}"))
        end
      end
    end
    if not found and os.time() - started > 2 then
      hl.timer(function() {unbind} end, {{ timeout = 1, type = "oneshot" }})
    end
  end, {{ non_consuming = true, ignore_mods = true }}))
end"#
    )
}

/// Does nothing when a newer call of `bind_clicks` took over.
fn unbind_clicks(id: &str) -> String {
    format!(
        r#"if sdich_clicks and sdich_clicks.id == "{id}" then
  for _, bind in ipairs(sdich_clicks.binds) do bind:remove() end
  sdich_clicks = nil
end"#
    )
}

/// Watches for clicks until it is dropped.
pub struct ClickWatch(UnixStream);

impl Drop for ClickWatch {
    fn drop(&mut self) {
        // Ends the thread that reads the events, and that one removes the binds.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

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

    /// The pointer and the monitor it is on.
    pub fn pointer(&self) -> Result<(Point, Monitor)> {
        let pointer = self.pointer_position()?;
        let monitors = self.monitors()?;
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.contains(pointer))
            .or(monitors.first())
            .context("Hyprland gave no monitors")?;
        Ok((pointer, monitor.clone()))
    }

    /// Wayland keeps the selected text, so it is never copied.
    pub fn selection(&self, _may_copy: bool) -> Result<Selection> {
        Ok(match clipboard::selection()? {
            Some(text) => Selection::Told(text),
            None => Selection::Nothing,
        })
    }

    fn pointer_position(&self) -> Result<Point> {
        let value = self.json("cursorpos")?;
        match (value["x"].as_f64(), value["y"].as_f64()) {
            (Some(x), Some(y)) => Ok(Point {
                x: x as f32,
                y: y as f32,
            }),
            _ => bail!("Hyprland gave no pointer position"),
        }
    }

    fn monitors(&self) -> Result<Vec<Monitor>> {
        let value = self.json("monitors")?;
        let list = value.as_array().context("Hyprland gave no monitors")?;
        Ok(list.iter().filter_map(parse_monitor).collect())
    }

    /// Every key that works outside a submap.
    pub fn binds(&self) -> Result<Vec<Bind>> {
        let value = self.json("binds")?;
        let list = value.as_array().context("Hyprland gave no key binds")?;
        Ok(list.iter().filter_map(parse_bind).collect())
    }

    /// Reads the config files of Hyprland again.
    pub fn reload(&self) -> Result<()> {
        match self.request("reload")?.trim() {
            "ok" => Ok(()),
            answer => bail!("Hyprland did not reload: {answer}"),
        }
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

    /// Calls `clicked` for every mouse press outside the layer `namespace`. A Hyprland that still
    /// uses the older config language reports none.
    pub fn watch_clicks_outside(
        &self,
        namespace: &'static str,
        clicked: impl Fn() + Send + 'static,
    ) -> Result<ClickWatch> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = format!("{}-{number}", std::process::id());
        let events = UnixStream::connect(self.socket.with_file_name(".socket2.sock"))
            .context("cannot reach Hyprland's events")?;
        let watch = ClickWatch(events.try_clone()?);
        let hyprland = self.clone();
        // Not in the thread, so a later call always comes later in Hyprland too.
        let answer = self.request(&format!("eval {}", bind_clicks(namespace, &id)))?;
        if answer.trim() != "ok" {
            bail!("Hyprland refused to report clicks: {}", answer.trim());
        }
        std::thread::spawn(move || {
            let expected = format!("custom>>{CLICK_OUTSIDE} {id}");
            for line in BufReader::new(events).lines().map_while(Result::ok) {
                if line == expected {
                    clicked();
                }
            }
            let _ = hyprland.request(&format!("eval {}", unbind_clicks(&id)));
        });
        Ok(watch)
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

fn parse_bind(value: &Value) -> Option<Bind> {
    if value["submap"]
        .as_str()
        .is_some_and(|name| !name.is_empty())
    {
        return None;
    }
    Some(Bind {
        mods: value["modmask"].as_u64()?.try_into().ok()?,
        key: value["key"].as_str()?.into(),
        description: value["description"].as_str().unwrap_or_default().into(),
    })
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
    fn a_bind_in_a_submap_is_left_out() {
        let bind = |submap| {
            let value = serde_json::json!({
                "modmask": 68, "key": "E", "submap": submap, "description": "Emojis",
            });
            parse_bind(&value)
        };
        assert!(bind("resize").is_none());
        let bind = bind("").unwrap();
        assert_eq!((bind.mods, bind.key.as_str()), (68, "E"));
    }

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
