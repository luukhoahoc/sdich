//! The small icon beside selected text. A click on it opens the popup.

use gpui_kit::*;
use sdich_platform::placement::Placement;

use crate::daemon::Daemon;
use crate::{popup, style};

pub const SIZE: f32 = 28.0;

pub struct Icon {
    pub daemon: WeakEntity<Daemon>,
}

pub fn options(placement: Placement, display: Option<DisplayId>) -> WindowOptions {
    popup::surface("sdich-icon", placement, size(px(SIZE), px(SIZE)), display)
}

impl Render for Icon {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("icon")
            .size_full()
            .cursor_pointer()
            .hover(|icon| icon.opacity(0.85))
            .child(style::mark(SIZE as u32))
            .on_click(cx.listener(|this, _, _, cx| {
                let daemon = this.daemon.clone();
                // The click closes this window, so it must not be in use.
                cx.defer(move |cx| {
                    let _ = daemon.update(cx, |daemon, cx| daemon.open_icon(cx));
                });
            }))
    }
}
