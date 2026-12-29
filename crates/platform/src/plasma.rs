//! KDE Plasma 6 on Wayland. KWin runs small scripts for sdich and answers over D-Bus.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use zbus::zvariant::{DynamicType, Type};
use zbus::{Connection, block_on, connection};

use crate::{ActiveWindow, Monitor, Point};

mod keyboard;
mod shortcuts;

pub use shortcuts::{Action, Owner};

const KWIN: &str = "org.kde.KWin";
const PATIENCE: Duration = Duration::from_secs(2);
/// How long the user can hold the hotkey before a paste is given up.
const RELEASE_TIME: Duration = Duration::from_secs(5);
/// Between the end of a script and its answer.
const ANSWER_LAG: Duration = Duration::from_millis(100);
/// The object that KWin's scripts send their answer to.
const ANSWERS: &str = "/org/sdich/Desktop";
/// The effects for the popup and for the icons, named as their directories. Two, because a pinned popup
/// stays when a click closes the icons.
const EFFECTS: [&str; 2] = ["sdich", ICON_EFFECT];
const ICON_EFFECT: &str = "sdich-icon";
const EFFECT_ABOUT: &str = include_str!("plasma/effect/metadata.json");
const EFFECT_CODE: &str = include_str!("plasma/effect/main.js");
const ASK: &str = include_str!("plasma/ask.js");
/// A paste into these can run commands. Kept here too, because an older settings file misses them.
const TERMINALS: [&str; 2] = ["org.kde.konsole", "org.kde.yakuake"];

type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>;

struct Answers(Waiting);

#[zbus::interface(name = "org.sdich.Desktop")]
impl Answers {
    fn answer(&self, json: &str) {
        let Ok(value) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let asked = value["number"].as_u64();
        if let Some(sender) = asked.and_then(|number| self.0.lock().unwrap().remove(&number)) {
            let _ = sender.send(value);
        }
    }
}

#[derive(Clone)]
pub struct Plasma {
    bus: Connection,
    waiting: Waiting,
    clicks: mpsc::Sender<(&'static str, bool)>,
}

/// Lets a click outside close the popup or the icons until it is dropped.
pub struct ClickWatch {
    clicks: mpsc::Sender<(&'static str, bool)>,
    effect: &'static str,
}

impl Drop for ClickWatch {
    fn drop(&mut self) {
        let _ = self.clicks.send((self.effect, false));
    }
}

/// Whether this session says that it is Plasma.
pub fn is_session() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| {
        names
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("KDE"))
    })
}

impl Plasma {
    pub fn discover() -> Result<Self> {
        let waiting = Waiting::default();
        let bus = block_on(
            connection::Builder::session()
                .method_timeout(PATIENCE)
                .serve_at(ANSWERS, Answers(waiting.clone()))
                .build(),
        )
        .context("cannot reach the session bus")?;
        let (clicks, wanted) = mpsc::channel();
        let this = Self {
            bus,
            waiting,
            clicks,
        };
        let runs: bool = this.call(
            ("org.freedesktop.DBus", "/org/freedesktop/DBus"),
            "org.freedesktop.DBus",
            "NameHasOwner",
            &(KWIN,),
        )?;
        if !runs {
            bail!("KWin is not running");
        }
        let bus = this.bus.clone();
        std::thread::spawn(move || follow_clicks(&bus, &wanted));
        Ok(this)
    }

    fn call<B, R>(&self, at: (&str, &str), interface: &str, method: &str, body: &B) -> Result<R>
    where
        B: Serialize + DynamicType,
        R: DeserializeOwned + Type,
    {
        call(&self.bus, at, interface, method, body)
    }

    /// Runs a script in KWin, the only place that knows the pointer and the windows.
    fn ask(&self) -> Result<Value> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        /// One at a time, because KWin can give two scripts the same number.
        static TURN: Mutex<()> = Mutex::new(());
        const SCRIPTING: &str = "org.kde.kwin.Scripting";
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("sdich-ask-{}-{number}", std::process::id());
        let address = self.bus.unique_name().context("the bus gave no name")?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
        let file = PathBuf::from(runtime).join(format!("{name}.js"));
        let head =
            format!("const NUMBER = {number}, ADDRESS = \"{address}\", PATH = \"{ANSWERS}\";\n");
        std::fs::write(&file, head + ASK)?;
        let (sender, answer) = mpsc::channel();
        self.waiting.lock().unwrap().insert(number, sender);

        let scripting = (KWIN, "/Scripting");
        let path = file.to_string_lossy();
        let answer = self
            .call::<_, i32>(
                scripting,
                SCRIPTING,
                "loadScript",
                &(path.as_ref(), name.as_str()),
            )
            .and_then(|id| {
                let script = format!("/Scripting/Script{id}");
                let ran = self.call::<_, ()>((KWIN, &script), "org.kde.kwin.Script", "run", &());
                // KWin sends the answer before it says that the script ran.
                if ran.is_ok()
                    && let Ok(answer) = answer.recv_timeout(ANSWER_LAG)
                {
                    return Ok(answer);
                }
                // The number belongs to another script, which happens after one was unloaded. This
                // runs every script that waits, but takes longer.
                self.call::<_, ()>(scripting, SCRIPTING, "start", &())?;
                answer
                    .recv_timeout(PATIENCE)
                    .context("KWin did not answer in time")
            });
        self.waiting.lock().unwrap().remove(&number);
        let _ = std::fs::remove_file(&file);
        let _ = self.call::<_, bool>(scripting, SCRIPTING, "unloadScript", &(name,));
        answer
    }

    /// The pointer and the monitor it is on.
    pub fn pointer(&self) -> Result<(Point, Monitor)> {
        parse_pointer(&self.ask()?).context("KWin gave no pointer position")
    }

    /// `None` when no window has focus.
    pub fn active_window(&self) -> Result<Option<ActiveWindow>> {
        Ok(parse_window(&self.ask()?))
    }

    /// Closes the layer `namespace` at the next click outside. KWin does it, and the click goes on to
    /// the window under the pointer.
    pub fn watch_clicks_outside(&self, namespace: &str) -> ClickWatch {
        let effect = EFFECTS[usize::from(namespace == ICON_EFFECT)];
        let _ = self.clicks.send((effect, true));
        ClickWatch {
            clicks: self.clicks.clone(),
            effect,
        }
    }

    /// False when the user still holds a modifier after some seconds.
    pub fn wait_for_release(&self) -> Result<bool> {
        keyboard::wait_for_release(RELEASE_TIME)
    }

    pub fn paste(&self) -> Result<()> {
        keyboard::paste()
    }
}

fn call<B, R>(
    bus: &Connection,
    (service, path): (&str, &str),
    interface: &str,
    method: &str,
    body: &B,
) -> Result<R>
where
    B: Serialize + DynamicType,
    R: DeserializeOwned + Type,
{
    let answer = block_on(bus.call_method(Some(service), path, Some(interface), method, body))
        .with_context(|| format!("{service} refused {method}"))?;
    Ok(answer.body().deserialize()?)
}

/// Loads an effect while somebody watches for its clicks.
fn follow_clicks(bus: &Connection, wanted: &mpsc::Receiver<(&'static str, bool)>) {
    const AT: (&str, &str) = (KWIN, "/Effects");
    const INTERFACE: &str = "org.kde.kwin.Effects";
    let load = |effect: &str| call::<_, bool>(bus, AT, INTERFACE, "loadEffect", &(effect,));
    let unload = |effect: &str| call::<_, ()>(bus, AT, INTERFACE, "unloadEffect", &(effect,));
    for effect in EFFECTS {
        // One that a crashed sdich left would close a pinned popup.
        let _ = unload(effect);
        // Early, because KWin does not look for new effects in its first 20 seconds.
        let _ = write_effect(effect);
    }
    let mut watches: HashMap<&str, u32> = HashMap::new();
    for (effect, starts) in wanted {
        let watches = watches.entry(effect).or_default();
        if starts {
            *watches += 1;
            if *watches == 1 {
                let _ = write_effect(effect).and_then(|()| load(effect));
            }
        } else {
            *watches = watches.saturating_sub(1);
            if *watches == 0 {
                let _ = unload(effect);
            }
        }
    }
}

/// KWin loads effects only from its own directory.
fn write_effect(effect: &str) -> Result<()> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
        .context("HOME is not set")?;
    let dir = data.join("kwin/effects").join(effect);
    std::fs::create_dir_all(dir.join("contents/code"))?;
    let about = EFFECT_ABOUT.replace("\"sdich\"", &format!("\"{effect}\""));
    let code = format!("const ICONS = {};\n{EFFECT_CODE}", effect == ICON_EFFECT);
    for (name, text) in [("metadata.json", about), ("contents/code/main.js", code)] {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            continue;
        }
        std::fs::write(path, text)?;
    }
    Ok(())
}

fn parse_pointer(value: &Value) -> Option<(Point, Monitor)> {
    let number = |value: &Value| value.as_f64().map(|number| number as f32);
    let screen = &value["screen"];
    Some((
        Point {
            x: number(&value["x"])?,
            y: number(&value["y"])?,
        },
        Monitor {
            name: screen["name"].as_str()?.into(),
            x: number(&screen["x"])?,
            y: number(&screen["y"])?,
            width: number(&screen["width"])?,
            height: number(&screen["height"])?,
        },
    ))
}

fn parse_window(value: &Value) -> Option<ActiveWindow> {
    let window = &value["window"];
    let class = window["class"].as_str().unwrap_or_default();
    Some(ActiveWindow {
        address: window["id"].as_str()?.into(),
        class: class.into(),
        tagged_terminal: TERMINALS
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_of_kwin_is_read() {
        let value = serde_json::json!({
            "number": 1, "x": 2000.5, "y": 20,
            "screen": { "name": "DP-1", "x": 1920, "y": 0, "width": 1440, "height": 900 },
            "window": { "id": "{a}", "class": "org.kde.konsole" },
        });
        let (pointer, monitor) = parse_pointer(&value).unwrap();
        assert!(monitor.contains(pointer));
        // Refused even when the settings do not list it.
        assert!(parse_window(&value).unwrap().is_terminal(&[]));
        let empty = serde_json::json!({ "number": 1, "window": null });
        assert!(parse_window(&empty).is_none() && parse_pointer(&empty).is_none());
    }
}
