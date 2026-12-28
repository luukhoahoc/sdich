//! The normal window: text to type or paste on the left, its translation on the right, and the
//! providers and the settings on the other tabs.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::tab::TabBar;
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::translator::Translator;
use serde_json::{Value, json};

use crate::daemon::{self, Daemon};
use crate::hotkeys::Keys;
use crate::popup::Phase;
use crate::providers::ProvidersView;
use crate::settings::SettingsView;
use crate::style;
use crate::text::{self, tr};

/// How long typing must stop before the text is sent.
const TYPING_PAUSE: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Translate,
    Providers,
    Settings,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Translate, Self::Providers, Self::Settings];

    fn id(self) -> &'static str {
        match self {
            Self::Translate => "translate",
            Self::Providers => "providers",
            Self::Settings => "settings",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Translate => tr("Translate", "Dịch"),
            Self::Providers => tr("Providers", "Provider"),
            Self::Settings => tr("Settings", "Cài đặt"),
        }
    }
}

pub struct MainWindow {
    translator: Arc<Translator>,
    pub tab: Tab,
    source: Entity<TextareaState>,
    providers: Entity<ProvidersView>,
    settings: Entity<SettingsView>,
    /// A direction chosen with the swap button. `None` is automatic.
    to: Option<String>,
    result: Option<Phase>,
    generation: u64,
    copied: bool,
    _typing: Subscription,
}

fn source_hint() -> &'static str {
    tr("Type or paste text here", "Gõ hoặc dán chữ vào đây")
}

pub fn options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(820.0), px(520.0)), cx)),
        window_min_size: Some(size(px(560.0), px(360.0))),
        app_id: Some("sdich".into()),
        titlebar: Some(TitlebarOptions {
            title: Some("sdich".into()),
            ..TitlebarOptions::default()
        }),
        // The desktop draws the frame.
        window_decorations: Some(WindowDecorations::Server),
        ..WindowOptions::default()
    }
}

impl MainWindow {
    pub fn new(
        daemon: WeakEntity<Daemon>,
        translator: Arc<Translator>,
        keys: Keys,
        tab: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let source = cx.new(|cx| TextareaState::new(window, cx).placeholder(source_hint()));
        let typing = cx.subscribe_in(&source, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.translate(TYPING_PAUSE, cx);
            }
        });
        let providers = cx.new(|cx| ProvidersView::new(translator.clone(), window, cx));
        let settings = cx.new(|cx| SettingsView::new(daemon, translator.clone(), keys, window, cx));
        let mut this = Self {
            translator,
            tab,
            source,
            providers,
            settings,
            to: None,
            result: None,
            generation: 0,
            copied: false,
            _typing: typing,
        };
        this.show(tab, window, cx);
        #[cfg(target_os = "macos")]
        crate::permission::watch(cx);
        this
    }

    pub fn show(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        match tab {
            Tab::Translate => self
                .source
                .update(cx, |source, cx| source.focus(window, cx)),
            Tab::Providers => self.providers.update(cx, |view, cx| view.detect(cx)),
            Tab::Settings => self
                .settings
                .update(cx, |view, cx| view.refresh(window, cx)),
        }
        cx.notify();
    }

    /// Follows the language of the interface. Other labels are read again with every frame.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.source.update(cx, |source, cx| {
            source.set_placeholder(source_hint(), window, cx);
        });
        self.providers
            .update(cx, |view, cx| view.relabel(window, cx));
        self.settings
            .update(cx, |view, cx| view.relabel(window, cx));
    }

    /// Shows a change of smart editing that was made outside the settings.
    pub fn show_smart(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.update(cx, |view, cx| view.show_smart(on, cx));
    }

    /// Translates `text` into `to`, or into the automatic language.
    pub fn set_text(
        &mut self,
        text: String,
        to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.to = to;
        self.source
            .update(cx, |source, cx| source.set_value(text, window, cx));
        self.translate(Duration::ZERO, cx);
    }

    pub fn status(&self, cx: &App) -> Value {
        let (phase, text) = match &self.result {
            None => ("empty", ""),
            Some(Phase::Loading) => ("loading", ""),
            Some(Phase::Done(done)) => ("done", done.text.as_str()),
            Some(Phase::Failed(reason)) => ("failed", reason.as_str()),
        };
        json!({
            "tab": self.tab.id(),
            "providers": self.providers.read(cx).status(cx),
            "settings": self.settings.read(cx).status(cx),
            "source": self.source.read(cx).value().as_ref(),
            "phase": phase,
            "text": text,
        })
    }

    fn translate(&mut self, pause: Duration, cx: &mut Context<Self>) {
        self.generation += 1;
        self.copied = false;
        let generation = self.generation;
        let text = self.source.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.result = None;
            self.to = None;
            cx.notify();
            return;
        }
        let translator = self.translator.clone();
        let to = self.to.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let current = this.update(cx, |this, cx| {
                let current = this.generation == generation;
                if current {
                    this.result = Some(Phase::Loading);
                    cx.notify();
                }
                current
            });
            if !current.unwrap_or(false) {
                return;
            }
            let result = cx
                .background_spawn(async move { translator.translate(&text, to.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.result = Some(match result {
                        Ok(done) => Phase::Done(done),
                        Err(error) => Phase::Failed(text::exhausted(&error)),
                    });
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Puts the translation on the left and translates it back.
    fn swap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Phase::Done(done)) = &self.result {
            let to = done.source.map(String::from);
            self.set_text(done.text.clone(), to, window, cx);
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(style::mark(26))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("sdich"))
            .child(div().flex_1())
            .child(
                TabBar::new("tabs")
                    .segmented()
                    .children(Tab::ALL.map(Tab::label))
                    .selected_index(self.tab as usize)
                    .on_click(cx.listener(|this, index: &usize, window, cx| {
                        this.show(Tab::ALL[*index], window, cx);
                    })),
            )
    }

    fn translate_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let result = div()
            .id("result")
            .size_full()
            .px_3()
            // Puts the first line level with the first line of the text field.
            .py(px(6.0))
            .text_sm()
            .overflow_y_scroll()
            .rounded(theme.radius)
            .bg(theme.muted)
            .border_1()
            .border_color(theme.border);
        let result = match &self.result {
            None => result
                .text_color(theme.muted_foreground)
                .child(tr("The translation appears here", "Bản dịch hiện ở đây")),
            Some(Phase::Loading) => result
                .flex()
                .flex_col()
                .gap_2()
                .child(Skeleton::new().h_4().w(relative(0.9)))
                .child(Skeleton::new().h_4().w(relative(0.6))),
            Some(Phase::Done(done)) => result.child(SharedString::from(done.text.clone())),
            Some(Phase::Failed(reason)) => result
                .text_color(theme.danger)
                .child(SharedString::from(reason.clone())),
        };
        let done = match &self.result {
            Some(Phase::Done(done)) => Some(done),
            _ => None,
        };
        let label = done.map(|done| {
            let from = done.source.unwrap_or("auto").to_uppercase();
            let to = done.target.to_uppercase();
            let key = done
                .key
                .as_ref()
                .map_or(String::new(), |tail| format!(" · …{tail}"));
            format!("{from} → {to} · {}{key}", done.provider_name)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(Textarea::new(&self.source).h(relative(1.0))),
                    )
                    .child(div().flex_1().min_w_0().h_full().child(result)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .children(label),
                    )
                    .child(
                        Button::new("swap")
                            .label(tr("Swap", "Đảo chiều"))
                            .tooltip(tr("Translate the result back", "Dịch ngược bản dịch này"))
                            .disabled(done.is_none())
                            .on_click(cx.listener(|this, _, window, cx| this.swap(window, cx))),
                    )
                    .child(
                        Button::new("copy")
                            .primary()
                            .label(if self.copied {
                                tr("Copied", "Đã chép")
                            } else {
                                tr("Copy translation", "Chép bản dịch")
                            })
                            .disabled(done.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Phase::Done(done)) = &this.result {
                                    daemon::copy(done.text.clone(), cx);
                                    this.copied = true;
                                    cx.notify();
                                }
                            })),
                    ),
            )
    }
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(any(windows, target_os = "macos"))]
        crate::surface::paint_frame(_window, cx.theme().mode.is_dark());
        #[cfg(target_os = "macos")]
        if !sdich_platform::macos::is_allowed() {
            return crate::permission::screen(cx)
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(self.tab == Tab::Translate, |body| {
                        body.child(self.translate_tab(cx))
                    })
                    .when(self.tab == Tab::Providers, |body| {
                        body.child(self.providers.clone())
                    })
                    .when(self.tab == Tab::Settings, |body| {
                        body.child(self.settings.clone())
                    }),
            )
            .into_any_element()
    }
}
