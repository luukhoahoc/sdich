//! Presses Ctrl+V through KWin's fake input, after the user let go of the hotkey.

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::{
    Event, OrgKdeKwinFakeInput,
};
use wayland_protocols_plasma::keystate::client::org_kde_kwin_keystate::{self, OrgKdeKwinKeystate};

/// Key codes of the kernel.
const LEFT_CTRL: u32 = 29;
const V: u32 = 47;
/// Alt, Ctrl, Shift, Super and AltGr in the protocol, and its state for a key that is down.
const MODIFIERS: std::ops::RangeInclusive<u32> = 3..=7;
const PRESSED: u32 = 3;

struct Quiet;

impl Dispatch<WlRegistry, GlobalListContents> for Quiet {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdeKwinFakeInput, ()> for Quiet {
    fn event(
        _: &mut Self,
        _: &OrgKdeKwinFakeInput,
        _: Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// The modifiers that are down.
#[derive(Default)]
struct Held(Vec<u32>);

impl Dispatch<WlRegistry, GlobalListContents> for Held {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdeKwinKeystate, ()> for Held {
    fn event(
        held: &mut Self,
        _: &OrgKdeKwinKeystate,
        event: org_kde_kwin_keystate::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let org_kde_kwin_keystate::Event::StateChanged { key, state } = event {
            held.0.retain(|other| *other != key);
            if MODIFIERS.contains(&key) && state == PRESSED {
                held.0.push(key);
            }
        }
    }
}

/// Waits until no modifier is down, because KWin adds the ones the user holds to a paste. False when
/// one still is after `patience`.
pub fn wait_for_release(patience: Duration) -> Result<bool> {
    let connection = Connection::connect_to_env().context("cannot reach KWin")?;
    let (globals, mut queue) = registry_queue_init::<Held>(&connection)?;
    let keys: OrgKdeKwinKeystate = globals
        .bind(&queue.handle(), 5..=5, ())
        .context("KWin does not tell which keys are down")?;
    let deadline = Instant::now() + patience;
    let mut held = Held::default();
    loop {
        keys.fetchStates();
        queue.roundtrip(&mut held)?;
        if held.0.is_empty() {
            return Ok(true);
        }
        if Instant::now() > deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

pub fn paste() -> Result<()> {
    let connection = Connection::connect_to_env().context("cannot reach KWin")?;
    let (globals, mut queue) = registry_queue_init::<Quiet>(&connection)?;
    let input: OrgKdeKwinFakeInput = globals
        .bind(&queue.handle(), 4..=5, ())
        .context("KWin does not let sdich paste")?;
    input.authenticate(
        "sdich".into(),
        "Paste a translation over the selected text".into(),
    );
    for (key, down) in [(LEFT_CTRL, 1), (V, 1), (V, 0), (LEFT_CTRL, 0)] {
        input.keyboard_key(key, down);
    }
    // Waits until KWin has read the keys.
    queue.roundtrip(&mut Quiet)?;
    Ok(())
}
