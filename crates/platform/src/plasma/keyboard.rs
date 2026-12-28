//! Presses Ctrl+V through KWin's fake input.

use anyhow::{Context, Result};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::{
    Event, OrgKdeKwinFakeInput,
};

/// Key codes of the kernel.
const LEFT_CTRL: u32 = 29;
const V: u32 = 47;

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
