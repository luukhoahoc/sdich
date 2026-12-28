//! The small surface next to the pointer that shows a translation. It never takes the keyboard.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::lang;
use sdich_core::translator::Translation;
use sdich_platform::placement::Side;
use serde_json::{Value, json};

use crate::daemon::{self, Daemon};
use crate::surface::Surface;
use crate::text::{self, tr};

pub const WIDTH: f32 = 420.0;
/// Longer translations scroll.
pub const MAX_HEIGHT: f32 = 400.0;
/// Height of the first frame, before the content is measured.
const FIRST_HEIGHT: f32 = 168.0;
/// Two lines of the original text. More of it scrolls.
const SOURCE_HEIGHT: f32 = 38.0;
const LANGUAGES_HEIGHT: f32 = 210.0;

pub enum Phase {
    Loading,
    Done(Translation),
    Failed(String),
}

/// What became of a replacement.
#[derive(Clone, PartialEq, Eq)]
pub enum Note {
    Replaced,
    /// Nothing was pasted, for this reason.
    Kept(String),
}

/// A result for the popup.
pub struct Finished {
    pub phase: Phase,
    pub note: Option<Note>,
    /// Smart editing wrote the text.
    pub edited: bool,
}

impl Finished {
    pub fn failed(reason: String) -> Self {
        Self {
            phase: Phase::Failed(reason),
            note: None,
            edited: false,
        }
    }
}

pub struct Popup {
    daemon: WeakEntity<Daemon>,
    pub source: String,
    pub phase: Phase,
    pub note: Option<Note>,
    /// The language of the translation, also while it is on its way.
    target: String,
    /// A language picked here. It counts for this text only.
    pub picked: Option<String>,
    /// A provider picked here, also for this text only.
    pub only: Option<&'static str>,
    /// The providers to pick from, as id and name.
    choices: Vec<(&'static str, &'static str)>,
    /// The list of providers is open.
    picking: bool,
    /// The languages picked last, while the list is open.
    languages: Option<Vec<String>>,
    pub from_image: bool,
    /// The text comes from a window that may take a paste.
    editable: bool,
    pub edited: bool,
    /// Stays after a click outside, and shows the next translation too.
    pub pinned: bool,
    surface: Surface,
    copied: bool,
}

/// The name of the popup in the compositor.
pub const NAMESPACE: &str = "sdich-popup";

/// The size before the content is measured.
pub fn first_size(surface: &Surface) -> Size<Pixels> {
    size(
        px(WIDTH),
        px(FIRST_HEIGHT.min(surface.placement.max_height)),
    )
}

impl Popup {
    pub fn new(daemon: WeakEntity<Daemon>, surface: Surface) -> Self {
        Self {
            daemon,
            source: String::new(),
            phase: Phase::Loading,
            note: None,
            target: String::new(),
            picked: None,
            only: None,
            choices: Vec::new(),
            picking: false,
            languages: None,
            from_image: false,
            editable: false,
            edited: false,
            pinned: false,
            surface,
            copied: false,
        }
    }

    /// Makes the popup ready for a new text. An empty one is still being read from a picture.
    pub fn take_text(
        &mut self,
        source: String,
        editable: bool,
        choices: Vec<(&'static str, &'static str)>,
    ) {
        self.choices = choices;
        self.only = None;
        self.source = source;
        self.editable = editable;
        self.from_image = false;
        self.start(String::new(), None);
    }

    /// Shows that a translation into `target` is on its way.
    pub fn start(&mut self, target: String, picked: Option<String>) {
        self.target = target;
        self.picked = picked;
        self.finish(Finished {
            phase: Phase::Loading,
            note: None,
            edited: false,
        });
    }

    pub fn finish(&mut self, done: Finished) {
        if let Phase::Done(translation) = &done.phase {
            self.target.clone_from(&translation.target);
        }
        self.phase = done.phase;
        self.note = done.note;
        self.edited = done.edited;
        self.languages = None;
        self.picking = false;
        self.copied = false;
    }

    pub fn status(&self) -> Value {
        let (phase, text) = match &self.phase {
            Phase::Loading => ("loading", ""),
            Phase::Done(done) => ("done", done.text.as_str()),
            Phase::Failed(reason) => ("failed", reason.as_str()),
        };
        let done = self.done();
        json!({
            "phase": phase, "text": text, "source": self.source, "target": self.target,
            "provider": done.map_or("", |done| &done.provider),
            "skipped": done.and_then(text::skipped),
            "note": self.note.as_ref().map(note_text),
            "replaced": self.note == Some(Note::Replaced),
            "edited": self.edited, "pinned": self.pinned, "languages": self.languages.is_some(),
            "providers": self.picking,
        })
    }

    fn done(&self) -> Option<&Translation> {
        match &self.phase {
            Phase::Done(done) => Some(done),
            _ => None,
        }
    }

    /// Runs `action` after this event: the daemon reads the popup, so it must not be borrowed.
    fn ask(
        &self,
        action: impl FnOnce(&mut Daemon, &mut Context<Daemon>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let daemon = self.daemon.clone();
        cx.defer(move |cx| {
            let _ = daemon.update(cx, action);
        });
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let from = lang::detect(&self.source).unwrap_or("auto").to_uppercase();
        let title = if !self.source.is_empty() {
            format!("{from} →")
        } else if matches!(self.phase, Phase::Loading) {
            tr("Reading the image", "Đang đọc ảnh").into()
        } else {
            tr("No translation", "Không có bản dịch").into()
        };
        let asked = self.only.and_then(|only| {
            let found = self.choices.iter().find(|(id, _)| *id == only);
            found.map(|(_, name)| name.to_string())
        });
        let mut provider = match self.done() {
            Some(done) => match &done.key {
                Some(tail) => format!("{} · …{tail}", done.provider_name),
                None => done.provider_name.clone(),
            },
            None => asked.unwrap_or_default(),
        };
        if self.edited {
            provider += tr(" · smart editing", " · chỉnh sửa thông minh");
        }
        let dim = cx.theme().muted_foreground;
        // With one provider there is nothing to pick.
        let can_pick = self.choices.len() > 1
            && !self.source.is_empty()
            && !matches!(self.phase, Phase::Loading);
        let provider = if can_pick {
            if provider.is_empty() {
                provider = tr("Provider", "Provider").into();
            }
            Button::new("provider")
                .label(provider)
                .dropdown_caret(true)
                .ghost()
                .xsmall()
                .max_w_full()
                .selected(self.picking)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.picking = !this.picking;
                    this.languages = None;
                    cx.notify();
                }))
                .into_any_element()
        } else {
            div()
                .truncate()
                .text_xs()
                .text_color(dim)
                .child(provider)
                .into_any_element()
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(div().text_sm().text_color(dim).child(title))
            .when(!self.source.is_empty(), |row| {
                row.child(
                    Button::new("language")
                        .label(text::language(&self.target))
                        .dropdown_caret(true)
                        .xsmall()
                        .selected(self.languages.is_some())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.picking = false;
                            this.languages = match this.languages {
                                Some(_) => None,
                                None => this
                                    .daemon
                                    .upgrade()
                                    .map(|daemon| daemon.read(cx).translator.config().recent),
                            };
                            cx.notify();
                        })),
                )
            })
            .child(div().flex().flex_1().min_w_0().child(provider))
            .child(
                Button::new("pin")
                    .icon(Icon::default().path("icons/pin.svg"))
                    .ghost()
                    .xsmall()
                    .selected(self.pinned)
                    .tooltip(if self.pinned {
                        tr("Unpin", "Bỏ ghim")
                    } else {
                        tr("Keep it open", "Ghim lại")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pinned = !this.pinned;
                        this.ask(|daemon, cx| daemon.follow_pin(cx), cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("close")
                    .icon(IconName::Close)
                    .ghost()
                    .xsmall()
                    .accessibility_label(tr("Close", "Đóng"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ask(|daemon, cx| daemon.close_popup(cx), cx);
                    })),
            )
    }

    fn original(&self, cx: &App) -> impl IntoElement {
        div()
            .id("source")
            .flex_none()
            .max_h(px(SOURCE_HEIGHT))
            .overflow_y_scroll()
            .pl_2()
            .border_l_2()
            .border_color(cx.theme().border)
            .text_xs()
            .line_height(px(SOURCE_HEIGHT / 2.0))
            .text_color(cx.theme().muted_foreground)
            .child(SharedString::from(self.source.clone()))
    }

    fn language_list(&self, recent: &[String], cx: &mut Context<Self>) -> impl IntoElement {
        let known = |code: &String| lang::LANGUAGES.iter().find(|other| other.code == code);
        let first = recent.iter().filter_map(known);
        let others = lang::LANGUAGES
            .iter()
            .filter(|language| !recent.iter().any(|code| code == language.code));
        let languages: Vec<&lang::Language> = first.chain(others).collect();
        let rows = languages.chunks(2).map(|pair| {
            div().flex().gap_1().children(pair.iter().map(|language| {
                let code = language.code;
                div()
                    .id(code)
                    .w(relative(0.5))
                    .px_2()
                    .py_1()
                    .rounded(px(6.0))
                    .text_sm()
                    .truncate()
                    .cursor_pointer()
                    .when(code == self.target, |item| {
                        item.text_color(cx.theme().primary)
                    })
                    .hover(|item| item.bg(cx.theme().accent))
                    .child(text::language_name(language))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask(move |daemon, cx| daemon.pick_language(code, cx), cx);
                    }))
            }))
        });
        div()
            .id("languages")
            .min_h_0()
            .max_h(px(LANGUAGES_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows.collect::<Vec<_>>())
    }

    fn provider_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let answered = self.done().map(|done| done.provider.as_str());
        let rows = self.choices.iter().map(|&(id, name)| {
            div()
                .id(id)
                .px_2()
                .py_1()
                .rounded(px(6.0))
                .text_sm()
                .cursor_pointer()
                .when(answered == Some(id), |item| {
                    item.text_color(cx.theme().primary)
                })
                .hover(|item| item.bg(cx.theme().accent))
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ask(move |daemon, cx| daemon.pick_provider(id, cx), cx);
                }))
        });
        div()
            .id("providers")
            .min_h_0()
            .max_h(px(LANGUAGES_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows.collect::<Vec<_>>())
    }

    fn body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div()
            .id("text")
            .min_h_0()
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

    /// One line under the translation: what became of the paste, or who did not answer.
    fn remark(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let theme = cx.theme();
        let (colour, remark) = match &self.note {
            Some(note @ Note::Replaced) => (theme.success, note_text(note)),
            Some(note) => (theme.warning, note_text(note)),
            None => (theme.warning, self.done().and_then(text::skipped)?),
        };
        Some(div().flex_none().text_xs().text_color(colour).child(remark))
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row = div().flex().flex_none().items_center().gap_2();
        if matches!(self.phase, Phase::Failed(_)) {
            return row.when(!self.source.is_empty(), |row| {
                row.child(
                    Button::new("retry")
                        .label(tr("Try again", "Thử lại"))
                        .small()
                        .primary()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ask(|daemon, cx| daemon.retry(cx), cx);
                        })),
                )
            });
        }
        let done = self.done().is_some();
        let replaced = self.note == Some(Note::Replaced);
        row.child(
            Button::new("copy")
                .label(if self.copied {
                    tr("Copied", "Đã chép")
                } else {
                    tr("Copy", "Chép")
                })
                .small()
                .primary()
                .disabled(!done)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(done) = this.done() {
                        daemon::copy(done.text.clone(), cx);
                        this.copied = true;
                        cx.notify();
                    }
                })),
        )
        .when(self.editable && !self.from_image && !replaced, |row| {
            row.child(
                Button::new("replace")
                    .label(tr("Replace", "Thay thế"))
                    .small()
                    .disabled(!done)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ask(|daemon, cx| daemon.replace_from_popup(cx), cx);
                    })),
            )
        })
        .when(self.from_image, |row| {
            row.child(
                Button::new("copy-source")
                    .label(tr("Copy source", "Chép chữ gốc"))
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        daemon::copy(this.source.clone(), cx);
                    })),
            )
        })
        .when(!self.source.is_empty() && !replaced, |row| {
            row.child(
                Button::new("window")
                    .label(tr("Open in window", "Mở trong cửa sổ"))
                    .ghost()
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ask(|daemon, cx| daemon.popup_to_window(cx), cx);
                    })),
            )
        })
    }
}

fn note_text(note: &Note) -> String {
    match note {
        Note::Replaced => tr(
            "Replaced. If nothing changed, that text cannot be edited.",
            "Đã thay thế. Nếu chữ không đổi thì chỗ đó không sửa được.",
        )
        .into(),
        Note::Kept(reason) => reason.clone(),
    }
}

impl Render for Popup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The component library's root does this for other windows. The popup has no such root,
        // because it draws a frame and a shadow inside the surface.
        window.set_rem_size(cx.theme().font_size);
        let card = div()
            .id("card")
            .relative()
            .flex_none()
            .w_full()
            .max_h(px(self.surface.placement.max_height))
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
            .when(!self.source.is_empty(), |card| {
                card.child(self.original(cx))
            });
        let card = match &self.languages {
            Some(recent) => card.child(self.language_list(recent, cx)),
            None if self.picking => card.child(self.provider_list(cx)),
            None => card
                .child(self.body(cx))
                .children(self.remark(cx))
                .child(self.footer(cx)),
        };
        // Makes the surface exactly as high as the card, so no click lands on empty space.
        let surface = self.surface.clone();
        let card = card.child(
            canvas(
                move |bounds, window, cx| {
                    let wanted = bounds.size.height.ceil();
                    if (window.viewport_size().height - wanted).abs() > px(0.5) {
                        window.defer(cx, move |window, cx| {
                            surface.resize(size(px(WIDTH), wanted), window, cx);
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
        match self.surface.placement.side {
            Side::Below => column.justify_start(),
            Side::Above => column.justify_end(),
        }
        .child(card)
    }
}
