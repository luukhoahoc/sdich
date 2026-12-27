//! The small icons beside selected text: one opens the popup, one replaces the text.

use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, Icon as Glyph, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::config::Config;
use sdich_platform::placement::Placement;

use crate::daemon::Daemon;
use crate::hotkeys::Hotkeys;
use crate::text::tr;
use crate::{popup, style};

/// Space between the two icons.
const GAP: f32 = 4.0;
/// How long the pointer rests on an icon before its name shows.
const TIP_DELAY: Duration = Duration::from_millis(450);
pub const TIP_HEIGHT: f32 = 26.0;
const TIP_PADDING: f32 = 10.0;
const TURN: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Read,
    Replace,
}

pub struct Icon {
    daemon: WeakEntity<Daemon>,
    size: u32,
    read: bool,
    replace: bool,
    hotkeys: Hotkeys,
    /// The replacement is on its way.
    pub busy: bool,
    /// The icon under the pointer.
    under: Option<Action>,
    /// Waits to show the name of that icon.
    tip: Option<Task<()>>,
}

impl Icon {
    pub fn new(
        daemon: WeakEntity<Daemon>,
        config: &Config,
        replace: bool,
        hotkeys: Hotkeys,
    ) -> Self {
        Self {
            daemon,
            size: config.icon_size,
            read: config.icon,
            replace,
            hotkeys,
            busy: false,
            under: None,
            tip: None,
        }
    }
}

/// The width of one icon or of both.
pub fn width(size: u32, both: bool) -> f32 {
    if both {
        2.0 * size as f32 + GAP
    } else {
        size as f32
    }
}

pub fn options(
    placement: Placement,
    width: f32,
    height: u32,
    display: Option<DisplayId>,
) -> WindowOptions {
    let size = size(px(width), px(height as f32));
    popup::surface("sdich-icon", placement, size, display)
}

impl Icon {
    pub fn start_work(&mut self) {
        self.busy = true;
        self.tip = None;
    }

    fn leave(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.under != Some(action) {
            return;
        }
        self.under = None;
        self.tip = None;
        let daemon = self.daemon.clone();
        cx.defer(move |cx| {
            let _ = daemon.update(cx, |daemon, cx| daemon.hide_tip(cx));
        });
    }

    /// Follows real movement: a new surface reports a pointer at its corner that is not there.
    fn enter(&mut self, action: Action, window: &Window, cx: &mut Context<Self>) {
        if self.busy || self.under == Some(action) {
            return;
        }
        self.under = Some(action);
        let daemon = self.daemon.clone();
        let (name, command) = match action {
            Action::Read => (tr("Translate to read", "Dịch để đọc"), "selection"),
            Action::Replace => (tr("Translate and replace", "Dịch thay thế"), "replace"),
        };
        let label: SharedString = match self.hotkeys.of(command) {
            Some(keys) => format!("{name} · {keys}").into(),
            None => name.into(),
        };
        let width = tip_width(&label, window, cx);
        let offset = match action {
            Action::Replace if self.read => self.size as f32 + GAP,
            _ => 0.0,
        };
        self.tip = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(TIP_DELAY).await;
            let _ = daemon.update(cx, |daemon, cx| daemon.show_tip(label, width, offset, cx));
        }));
    }

    fn button(&self, action: Action, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.size as f32;
        let id = match action {
            Action::Read => "read",
            Action::Replace => "replace",
        };
        div()
            .id(id)
            .size(px(size))
            .flex_none()
            .cursor_pointer()
            .hover(|icon| icon.opacity(0.85))
            .on_mouse_move(cx.listener(move |this, _, window, cx| {
                this.enter(action, window, cx);
            }))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                if !on {
                    this.leave(action, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.busy {
                    return;
                }
                let daemon = this.daemon.clone();
                // The click closes this window, so it must not be in use.
                cx.defer(move |cx| {
                    let _ = daemon.update(cx, |daemon, cx| match action {
                        Action::Read => daemon.open_icon(cx),
                        Action::Replace => daemon.replace_from_icon(cx),
                    });
                });
            }))
            .map(|icon| match action {
                Action::Read => icon.child(style::mark(self.size)),
                Action::Replace => icon
                    .flex()
                    .items_center()
                    .justify_center()
                    // The same corners as the mark of the app.
                    .rounded(px(size * 0.195))
                    .bg(cx.theme().primary)
                    .text_color(cx.theme().primary_foreground)
                    .child(arrows(size * 0.6, self.busy)),
            })
    }
}

fn arrows(size: f32, busy: bool) -> AnyElement {
    let arrows = Glyph::default()
        .path("icons/refresh-cw.svg")
        .with_size(px(size));
    if !busy {
        return arrows.into_any_element();
    }
    // Without motion effects only the lighter colour shows that it works.
    div()
        .opacity(0.6)
        .child(
            arrows.with_animation("turn", Animation::new(TURN).repeat(), |arrows, part| {
                arrows.transform(Transformation::rotate(percentage(part)))
            }),
        )
        .into_any_element()
}

impl Render for Icon {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(cx.theme().font_size);
        div()
            .size_full()
            .flex()
            .gap(px(GAP))
            .when(self.read, |row| row.child(self.button(Action::Read, cx)))
            .when(self.replace, |row| {
                row.child(self.button(Action::Replace, cx))
            })
    }
}

/// The name of an icon. The surface of the icon has no room for it, so it gets its own.
pub struct Tip(pub SharedString);

fn tip_width(label: &SharedString, window: &Window, cx: &App) -> f32 {
    let run = TextRun {
        len: label.len(),
        font: font(cx.theme().font_family.clone()),
        color: cx.theme().foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = cx.theme().font_size * 0.75;
    let line = window
        .text_system()
        .shape_line(label.clone(), size, &[run], None);
    f32::from(line.width).ceil() + 2.0 * TIP_PADDING + 2.0
}

pub fn tip_options(placement: Placement, width: f32, display: Option<DisplayId>) -> WindowOptions {
    let size = size(px(width), px(TIP_HEIGHT));
    popup::surface("sdich-tip", placement, size, display)
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(cx.theme().font_size);
        div()
            .size_full()
            .flex()
            .items_center()
            .px(px(TIP_PADDING))
            .rounded(px(6.0))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .font_family(cx.theme().font_family.clone())
            .text_xs()
            .whitespace_nowrap()
            .child(self.0.clone())
    }
}
