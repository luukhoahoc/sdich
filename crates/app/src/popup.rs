//! The small surface next to the pointer that shows a translation. It never takes the keyboard.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _};
use gpui_kit::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::translator::Translation;
use sdich_platform::placement::{Placement, Side};
use serde_json::{Value, json};

use crate::daemon::{self, Daemon};
use crate::style;

pub const WIDTH: f32 = 420.0;
/// Longer translations scroll.
pub const MAX_HEIGHT: f32 = 380.0;
/// Height of the first frame, before the content is measured.
const FIRST_HEIGHT: f32 = 132.0;
/// Header, footer and padding around the text.
const CHROME: f32 = 96.0;

pub enum Phase {
    Loading,
    Done(Translation),
    Failed(String),
}

pub struct Popup {
    daemon: WeakEntity<Daemon>,
    pub source: String,
    pub phase: Phase,
    /// Why a replacement was not pasted.
    pub note: Option<&'static str>,
    pub from_image: bool,
    placement: Placement,
    copied: bool,
}

/// The name of the popup in the compositor.
pub const NAMESPACE: &str = "sdich-popup";

pub fn options(placement: Placement, display: Option<DisplayId>) -> WindowOptions {
    let height = FIRST_HEIGHT.min(placement.max_height);
    surface(NAMESPACE, placement, size(px(WIDTH), px(height)), display)
}

/// A surface above the windows that never takes the keyboard.
pub fn surface(
    namespace: &str,
    placement: Placement,
    size: Size<Pixels>,
    display: Option<DisplayId>,
) -> WindowOptions {
    let (edge, top, bottom) = match placement.side {
        Side::Below => (Anchor::TOP, placement.margin, 0.0),
        Side::Above => (Anchor::BOTTOM, 0.0, placement.margin),
    };
    WindowOptions {
        titlebar: None,
        focus: false,
        display_id: display,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Point::default(),
            size,
        })),
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: namespace.to_string(),
            layer: Layer::Overlay,
            anchor: edge | Anchor::LEFT,
            // Ignore the space the bar reserves, or every margin would be off by its height.
            exclusive_zone: Some(px(-1.0)),
            exclusive_edge: None,
            margin: Some((px(top), px(0.0), px(bottom), px(placement.left))),
            keyboard_interactivity: KeyboardInteractivity::None,
        }),
        ..WindowOptions::default()
    }
}

impl Popup {
    pub fn new(daemon: WeakEntity<Daemon>, source: String, placement: Placement) -> Self {
        Self {
            daemon,
            source,
            phase: Phase::Loading,
            note: None,
            from_image: false,
            placement,
            copied: false,
        }
    }

    pub fn status(&self) -> Value {
        let (phase, text, provider, target) = match &self.phase {
            Phase::Loading => ("loading", "", "", ""),
            Phase::Done(done) => (
                "done",
                done.text.as_str(),
                done.provider.as_str(),
                done.target.as_str(),
            ),
            Phase::Failed(reason) => ("failed", reason.as_str(), "", ""),
        };
        json!({
            "phase": phase, "text": text, "provider": provider, "target": target,
            "note": self.note, "source": self.source,
        })
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = match &self.phase {
            Phase::Done(done) => {
                let from = done.source.unwrap_or("auto").to_uppercase();
                format!("{from} → {}", done.target.to_uppercase())
            }
            Phase::Loading if self.source.is_empty() => "Reading the image".into(),
            Phase::Loading => "Translating".into(),
            Phase::Failed(_) => "No translation".into(),
        };
        let provider = match &self.phase {
            Phase::Done(done) => match &done.key {
                Some(tail) => format!("{} · …{tail}", done.provider_name),
                None => done.provider_name.clone(),
            },
            _ => String::new(),
        };
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(style::mark(18))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(provider),
            )
            .child(
                Button::new("close")
                    .icon(IconName::Close)
                    .ghost()
                    .xsmall()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let _ = this.daemon.update(cx, |daemon, cx| daemon.close_popup(cx));
                    })),
            )
    }

    fn body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div()
            .id("text")
            .max_h(px((self.placement.max_height - CHROME).max(40.0)))
            .overflow_y_scroll()
            .text_sm()
            .line_height(relative(1.5));
        match &self.phase {
            Phase::Loading => body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .py_1()
                    .child(Skeleton::new().h_3().w(relative(0.92)))
                    .child(Skeleton::new().h_3().w(relative(0.7))),
            ),
            Phase::Done(done) => body.child(SharedString::from(done.text.clone())),
            Phase::Failed(reason) => body
                .text_color(cx.theme().danger)
                .child(SharedString::from(reason.clone())),
        }
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let done = matches!(self.phase, Phase::Done(_));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("copy")
                    .label(if self.copied { "Copied" } else { "Copy" })
                    .small()
                    .primary()
                    .disabled(!done)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Phase::Done(done) = &this.phase {
                            daemon::copy(done.text.clone(), cx);
                            this.copied = true;
                            cx.notify();
                        }
                    })),
            )
            .when(!self.from_image && self.note.is_none(), |row| {
                row.child(
                    Button::new("replace")
                        .label("Replace")
                        .small()
                        .disabled(!done)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let daemon = this.daemon.clone();
                            cx.defer(move |cx| {
                                let _ =
                                    daemon.update(cx, |daemon, cx| daemon.replace_from_popup(cx));
                            });
                        })),
                )
            })
            .when(self.from_image, |row| {
                row.child(
                    Button::new("copy-source")
                        .label("Copy source")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| {
                            daemon::copy(this.source.clone(), cx);
                        })),
                )
            })
            .when(!self.source.is_empty() && self.note.is_none(), |row| {
                row.child(
                    Button::new("window")
                        .label("Open in window")
                        .ghost()
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| {
                            // The popup reads itself in there, so it must not be borrowed.
                            let daemon = this.daemon.clone();
                            cx.defer(move |cx| {
                                let _ = daemon.update(cx, |daemon, cx| daemon.popup_to_window(cx));
                            });
                        })),
                )
            })
            .when_some(self.note, |row, note| {
                row.child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child(note),
                )
            })
    }
}

impl Render for Popup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The component library's root does this for other windows. The popup has no such root,
        // because it draws a frame and a shadow inside the surface.
        window.set_rem_size(cx.theme().font_size);
        let card = div()
            .relative()
            .flex_none()
            .w_full()
            .max_h(px(self.placement.max_height))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(10.0))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .child(self.header(cx))
            .child(self.body(cx))
            .child(self.footer(cx))
            // Makes the surface exactly as high as the card, so no click lands on empty space.
            .child(
                canvas(
                    |bounds, window, cx| {
                        let wanted = bounds.size.height.ceil();
                        if (window.viewport_size().height - wanted).abs() > px(0.5) {
                            window.defer(cx, move |window, _| {
                                window.resize(size(px(WIDTH), wanted));
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top(px(-1.0))
                .bottom(px(-1.0))
                .left_0()
                .right_0(),
            );
        let column = div()
            .size_full()
            .flex()
            .flex_col()
            .font_family(cx.theme().font_family.clone());
        match self.placement.side {
            Side::Below => column.justify_start(),
            Side::Above => column.justify_end(),
        }
        .child(card)
    }
}
