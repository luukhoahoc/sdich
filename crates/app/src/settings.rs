//! The settings tab. Every change is saved at once.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::config::{Appearance, Config, Ui};
use sdich_core::smart::{Style, Tone};
use sdich_core::translator::Translator;
use sdich_core::{lang, ocr};
use serde_json::{Value, json};

use crate::choice::{Choice, Choices};
use crate::daemon::Daemon;
use crate::hotkeys::Keys;
use crate::hotkeys_view::HotkeysView;
use crate::text::{self, tr};

/// How long typing must stop before the text is saved.
const TYPING_PAUSE: Duration = Duration::from_millis(400);
const SIDE_WIDTH: f32 = 200.0;
const FIELD_WIDTH: f32 = 260.0;
pub const NAME_WIDTH: f32 = 160.0;
const PROMPT_HEIGHT: f32 = 118.0;

// In the order of the names in `Field::choices`.
/// Apps as an example: window classes, programs on Windows, or bundle names on macOS.
const APPS: &str = if cfg!(windows) {
    "chrome, code"
} else if cfg!(target_os = "macos") {
    "com.google.Chrome, com.apple.Terminal"
} else {
    "kitty, code"
};
const INTERFACES: [Ui; 2] = [Ui::Vi, Ui::En];
const APPEARANCES: [Appearance; 3] = [Appearance::Omarchy, Appearance::Light, Appearance::Dark];
const ICON_SIZES: [u32; 3] = [28, 34, 40];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Translation,
    Smart,
    Hotkeys,
    Appearance,
    About,
}

impl Page {
    const ALL: [Self; 6] = [
        Self::General,
        Self::Translation,
        Self::Smart,
        Self::Hotkeys,
        Self::Appearance,
        Self::About,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Translation => "translation",
            Self::Smart => "smart",
            Self::Hotkeys => "hotkeys",
            Self::Appearance => "appearance",
            Self::About => "about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => tr("General", "Chung"),
            Self::Translation => tr("Translation", "Dịch"),
            Self::Smart => tr("Smart editing", "Chỉnh sửa thông minh"),
            Self::Hotkeys => tr("Hotkeys", "Phím tắt"),
            Self::Appearance => tr("Appearance", "Giao diện"),
            Self::About => tr("About", "Giới thiệu"),
        }
    }
}

/// The settings that are picked from a list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Target,
    Second,
    ReplaceInto,
    Style,
    Tone,
    Language,
    Theme,
    IconSize,
}

impl Field {
    const ALL: [Self; 8] = [
        Self::Target,
        Self::Second,
        Self::ReplaceInto,
        Self::Style,
        Self::Tone,
        Self::Language,
        Self::Theme,
        Self::IconSize,
    ];

    fn choices(self) -> SearchableVec<Choice> {
        let languages = || {
            let name = |language| Choice::new(text::language_name(language), language.code);
            lang::LANGUAGES.iter().map(name)
        };
        let choices: Vec<Choice> = match self {
            Self::Target | Self::Second => languages().collect(),
            Self::ReplaceInto => {
                let automatic = tr("Automatic, as for reading", "Tự động, như khi đọc");
                [Choice::new(automatic, "")]
                    .into_iter()
                    .chain(languages())
                    .collect()
            }
            Self::Style => numbered(Style::ALL.map(style_name)),
            Self::Tone => numbered(Tone::ALL.map(tone_name)),
            // Each language has its own name, so it is found in a foreign interface.
            Self::Language => numbered(["Tiếng Việt", "English"]),
            Self::Theme => numbered([system_colours(), tr("Light", "Sáng"), tr("Dark", "Tối")]),
            Self::IconSize => numbered([
                tr("Small, 28 px", "Nhỏ, 28 px"),
                tr("Medium, 34 px", "Vừa, 34 px"),
                tr("Large, 40 px", "Lớn, 40 px"),
            ]),
        };
        SearchableVec::new(choices)
    }

    fn value(self, config: &Config) -> String {
        match self {
            Self::Target => config.target.clone(),
            Self::Second => config.second.clone(),
            Self::ReplaceInto => config.replace_into.clone().unwrap_or_default(),
            Self::Style => position(&Style::ALL, config.smart.style),
            Self::Tone => position(&Tone::ALL, config.smart.tone),
            Self::Language => position(&INTERFACES, config.ui()),
            Self::Theme => position(&APPEARANCES, config.appearance),
            Self::IconSize => position(&ICON_SIZES, config.icon_size),
        }
    }

    fn set(self, config: &mut Config, value: &str) {
        let number = || value.parse::<usize>().unwrap_or_default();
        match self {
            Self::Target => config.set_target(value),
            Self::Second => config.set_second(value),
            Self::ReplaceInto => {
                config.replace_into = (!value.is_empty()).then(|| value.into());
            }
            Self::Style => config.smart.style = Style::ALL[number()],
            Self::Tone => config.smart.tone = Tone::ALL[number()],
            Self::Language => config.language = Some(INTERFACES[number()]),
            Self::Theme => config.appearance = APPEARANCES[number()],
            Self::IconSize => config.icon_size = ICON_SIZES[number()],
        }
    }
}

fn numbered<const N: usize>(names: [&'static str; N]) -> Vec<Choice> {
    let names = names.into_iter().enumerate();
    names
        .map(|(at, name)| Choice::new(name, at.to_string()))
        .collect()
}

fn position<T: PartialEq>(all: &[T], wanted: T) -> String {
    let at = all.iter().position(|other| *other == wanted);
    at.unwrap_or_default().to_string()
}

fn style_name(style: Style) -> &'static str {
    match style {
        Style::Proofread => tr("Translate and correct", "Dịch và sửa lỗi"),
        Style::Rewrite => tr("Translate and rewrite", "Dịch và viết lại"),
        Style::Paragraph => tr(
            "Write a paragraph (adds content)",
            "Viết thành đoạn (có thêm ý)",
        ),
    }
}

fn tone_name(tone: Tone) -> &'static str {
    match tone {
        Tone::Natural => tr("Natural", "Tự nhiên"),
        Tone::Professional => tr("Professional", "Chuyên nghiệp"),
        Tone::Friendly => tr("Friendly", "Thân thiện"),
        Tone::Formal => tr("Formal", "Trang trọng"),
        Tone::Concise => tr("Concise", "Ngắn gọn"),
    }
}

pub struct SettingsView {
    daemon: WeakEntity<Daemon>,
    translator: Arc<Translator>,
    config: Config,
    page: Page,
    lists: Vec<(Field, Entity<Choices>)>,
    never_in: Entity<InputState>,
    /// The prompt of the chosen style.
    prompt: Entity<TextareaState>,
    /// Installed Tesseract packs.
    packs: Vec<String>,
    keys: Keys,
    hotkeys: Entity<HotkeysView>,
    message: Option<Result<(), String>>,
    /// Why sdich cannot start with the session.
    setup_problem: Option<String>,
    /// The last change. The next one waits for it, so they are saved in order.
    saving: Option<Task<()>>,
    typing: Option<Task<()>>,
    _changes: Vec<Subscription>,
}

/// Window classes from a list a person typed.
fn classes(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|class| !class.is_empty())
        .map(String::from)
        .collect()
}

/// Turns one language of `eng+vie` on or off. The last one cannot be turned off.
fn toggle_pack(current: &str, pack: &str) -> String {
    let mut packs: Vec<&str> = current.split('+').filter(|pack| !pack.is_empty()).collect();
    match packs.iter().position(|other| *other == pack) {
        Some(at) if packs.len() > 1 => {
            packs.remove(at);
        }
        Some(_) => {}
        None => packs.push(pack),
    }
    packs.join("+")
}

impl SettingsView {
    pub fn new(
        daemon: WeakEntity<Daemon>,
        translator: Arc<Translator>,
        keys: Keys,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        type Chosen = SelectEvent<SearchableVec<Choice>>;
        let mut changes = Vec::new();
        let lists: Vec<(Field, Entity<Choices>)> = Field::ALL
            .into_iter()
            .map(|field| {
                let is_long = matches!(field, Field::Target | Field::Second | Field::ReplaceInto);
                let list = cx.new(|cx| {
                    SelectState::new(field.choices(), None, window, cx).searchable(is_long)
                });
                changes.push(cx.subscribe_in(
                    &list,
                    window,
                    move |this, _, event: &Chosen, window, cx| {
                        if let SelectEvent::Confirm(Some(value)) = event {
                            // The prompt on the screen belongs to the style before this change.
                            this.save_typed(cx);
                            let value = value.clone();
                            this.change(move |config| field.set(config, &value), cx);
                            this.show_values(window, cx);
                        }
                    },
                ));
                (field, list)
            })
            .collect();
        let never_in = cx.new(|cx| InputState::new(window, cx).placeholder(APPS));
        let prompt = cx.new(|cx| TextareaState::new(window, cx));
        let typed = |this: &mut Self, event: &InputEvent, cx: &mut Context<Self>| match event {
            InputEvent::Change => {
                // Not tied to the window, so text typed just before closing it is saved.
                this.typing = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(TYPING_PAUSE).await;
                    let _ = this.update(cx, Self::save_typed);
                }));
            }
            InputEvent::Blur | InputEvent::PressEnter { .. } => this.save_typed(cx),
            _ => {}
        };
        let hotkeys = cx.new(|cx| HotkeysView::new(keys.clone(), window, cx));
        // Its message is shown below the page.
        changes.push(cx.observe(&hotkeys, |_, _, cx| cx.notify()));
        changes.push(cx.subscribe(&never_in, move |this, _, event, cx| typed(this, event, cx)));
        changes.push(cx.subscribe(&prompt, move |this, _, event, cx| typed(this, event, cx)));
        Self {
            daemon,
            config: translator.config(),
            translator,
            page: Page::General,
            lists,
            never_in,
            prompt,
            packs: Vec::new(),
            keys,
            hotkeys,
            message: None,
            setup_problem: None,
            saving: None,
            typing: None,
            _changes: changes,
        }
    }

    /// Shows the settings as they are now. The command line can change them too.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config = self.translator.config();
        self.message = None;
        self.name_choices(window, cx);
        self.show_values(window, cx);
        self.hotkeys.update(cx, |view, cx| view.refresh(window, cx));
        let never_in = self.config.icon_never_in.join(", ");
        self.never_in
            .update(cx, |input, cx| input.set_value(never_in, window, cx));
        if cfg!(target_os = "linux") {
            cx.spawn(async move |this, cx| {
                let packs = cx.background_spawn(async { ocr::installed() }).await;
                let _ = this.update(cx, |this, cx| {
                    this.packs = packs;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// Follows the language of the interface.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_typed(cx);
        self.config.language = self.translator.config().language;
        self.name_choices(window, cx);
        self.show_values(window, cx);
    }

    /// Shows a change of smart editing that was made with the hotkey or in the tray.
    pub fn show_smart(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.smart.on = on;
        cx.notify();
    }

    fn name_choices(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (field, list) in &self.lists {
            list.update(cx, |list, cx| list.set_items(field.choices(), window, cx));
        }
    }

    fn show_values(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (field, list) in &self.lists {
            let value = field.value(&self.config);
            list.update(cx, |list, cx| list.set_selected_value(&value, window, cx));
        }
        let prompt = self.config.smart.prompt(self.config.ui()).to_string();
        self.prompt
            .update(cx, |input, cx| input.set_value(prompt, window, cx));
    }

    fn save_typed(&mut self, cx: &mut Context<Self>) {
        self.typing = None;
        let wanted = classes(&self.never_in.read(cx).value());
        if wanted != self.config.icon_never_in {
            self.change(move |config| config.icon_never_in.clone_from(&wanted), cx);
        }
        let prompt = self.prompt.read(cx).value().to_string();
        let mut edited = self.config.smart.clone();
        edited.set_prompt(&prompt);
        if edited != self.config.smart {
            self.change(move |config| config.smart.set_prompt(&prompt), cx);
        }
    }

    fn change(&mut self, change: impl Fn(&mut Config) + Send + 'static, cx: &mut Context<Self>) {
        change(&mut self.config);
        cx.notify();
        let before = self.saving.take();
        let translator = self.translator.clone();
        self.saving = Some(cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                before.await;
            }
            let saved = cx
                .background_spawn(async move { translator.update(change) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.message = Some(saved.map_err(|error| format!("{error:#}")));
                let _ = this
                    .daemon
                    .update(cx, |daemon, cx| daemon.follow_config(cx));
                cx.notify();
            });
        }));
    }

    /// The line in the setup file must ask for this setting, and an older one does not.
    fn set_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change(move |config| config.autostart = on, cx);
        let keys = self.keys.clone();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move { keys.follow_session(on) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.setup_problem = done.err();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn status(&self, cx: &App) -> Value {
        json!({
            "page": self.page.id(),
            "saved": matches!(self.message, Some(Ok(()))),
            "packs": self.packs,
            "hotkeys": self.hotkeys.read(cx).status(),
            "problem": self.setup_problem,
        })
    }

    fn row(&self, name: &'static str, hint: &'static str, cx: &App) -> Div {
        div()
            .flex()
            // In a narrow window the control goes below its name.
            .flex_wrap()
            .items_center()
            .gap_x_4()
            .gap_y_2()
            .py_2p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(NAME_WIDTH))
                    .child(div().text_sm().child(name))
                    .when(!hint.is_empty(), |label| {
                        label.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(hint),
                        )
                    }),
            )
    }

    fn ocr_packs(&self, cx: &mut Context<Self>) -> Div {
        let chosen: Vec<&str> = self.config.ocr_lang.split('+').collect();
        // A chosen pack that is not installed is shown too, so it can be turned off.
        let not_installed = tr("not installed", "chưa cài");
        let missing = chosen
            .iter()
            .filter(|pack| !self.packs.iter().any(|other| other == *pack))
            .map(|pack| (pack.to_string(), format!("{pack} ({not_installed})")));
        let packs = self.packs.iter().map(|pack| (pack.clone(), pack.clone()));
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap_3()
            .children(packs.chain(missing).map(|(pack, label)| {
                Checkbox::new(SharedString::from(format!("pack-{pack}")))
                    .accessibility_label(label.clone())
                    // Its own label cuts off the lower part of a "g".
                    .child(div().pb(px(2.0)).child(label))
                    .checked(chosen.contains(&pack.as_str()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let pack = pack.clone();
                        this.change(
                            move |config| config.ocr_lang = toggle_pack(&config.ocr_lang, &pack),
                            cx,
                        );
                    }))
            }))
    }
}

impl SettingsView {
    fn switch(
        &self,
        id: &'static str,
        read: impl Fn(&Config) -> bool,
        set: fn(&mut Config, bool),
        cx: &mut Context<Self>,
    ) -> Switch {
        Switch::new(id)
            .checked(read(&self.config))
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                let on = *on;
                this.change(move |config| set(config, on), cx);
            }))
    }

    fn list(&self, wanted: Field) -> impl IntoElement + use<> {
        let list = self.lists.iter().find(|(field, _)| *field == wanted);
        div()
            .w(px(FIELD_WIDTH))
            .flex_none()
            .children(list.map(|(_, list)| Select::new(list).small()))
    }

    fn general(&self, cx: &mut Context<Self>) -> Div {
        let icons = self.config.icon || self.config.replace_icon;
        page()
            .child(
                self.row(
                    tr("Icon to read", "Icon dịch để đọc"),
                    tr(
                        "Beside selected text. Nothing is sent before you click it",
                        "Hiện cạnh chữ đang chọn. Chưa bấm thì chưa gửi gì",
                    ),
                    cx,
                )
                .child(self.switch(
                    "icon",
                    |config| config.icon,
                    |config, on| config.icon = on,
                    cx,
                )),
            )
            .child(
                self.row(
                    tr("Icon to replace", "Icon dịch thay thế"),
                    tr(
                        "Pastes the translation over the selected text",
                        "Dán bản dịch đè lên chữ đang chọn",
                    ),
                    cx,
                )
                .child(self.switch(
                    "replace-icon",
                    |config| config.replace_icon,
                    |config, on| config.replace_icon = on,
                    cx,
                )),
            )
            .when(icons, |page| {
                page.child(
                    self.row(
                        tr("Never show them in", "Không hiện icon trong"),
                        if cfg!(target_os = "linux") {
                            tr(
                                "Window classes, separated by commas",
                                "Tên lớp cửa sổ, cách nhau bằng dấu phẩy",
                            )
                        } else if cfg!(target_os = "macos") {
                            tr(
                                "Bundle identifiers of apps, separated by commas",
                                "Bundle identifier của app, cách nhau bằng dấu phẩy",
                            )
                        } else {
                            tr(
                                "Names of programs, separated by commas",
                                "Tên chương trình, cách nhau bằng dấu phẩy",
                            )
                        },
                        cx,
                    )
                    .child(
                        div()
                            .w(px(FIELD_WIDTH))
                            .flex_none()
                            .child(Input::new(&self.never_in).small()),
                    ),
                )
            })
            // Only Linux can read a screen region so far.
            .when(cfg!(target_os = "linux"), |page| {
                page.child(
                    self.row(
                        tr("Languages in pictures", "Ngôn ngữ trong ảnh"),
                        tr(
                            "Tesseract packs on this machine",
                            "Các gói Tesseract trên máy này",
                        ),
                        cx,
                    )
                    .child(self.ocr_packs(cx)),
                )
            })
            .child(
                self.row(
                    tr("Start with the session", "Chạy cùng phiên đăng nhập"),
                    if self.keys.start_sdich() {
                        tr(
                            "When off, the first hotkey starts it",
                            "Khi tắt, phím tắt đầu tiên sẽ khởi động sdich",
                        )
                    } else {
                        tr(
                            "Hotkeys work only while sdich runs",
                            "Phím tắt chỉ chạy khi sdich đang mở",
                        )
                    },
                    cx,
                )
                .child(
                    Switch::new("autostart")
                        .checked(self.config.autostart)
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            this.setup_problem = None;
                            this.set_autostart(*on, cx);
                        })),
                ),
            )
            .child(
                self.row(tr("Notifications", "Thông báo"), "", cx)
                    .child(self.switch(
                        "notifications",
                        |config| config.notifications,
                        |config, on| config.notifications = on,
                        cx,
                    )),
            )
    }

    fn translation(&self, cx: &mut Context<Self>) -> Div {
        page()
            .child(
                self.row(tr("Translate to", "Dịch sang"), "", cx)
                    .child(self.list(Field::Target)),
            )
            .child(
                self.row(
                    tr("Second language", "Ngôn ngữ thứ hai"),
                    tr(
                        "Used when the text is already in the first one",
                        "Dùng khi chữ đã là ngôn ngữ ở trên",
                    ),
                    cx,
                )
                .child(self.list(Field::Second)),
            )
            .child(
                self.row(
                    tr("Replace into", "Khi thay thế, dịch sang"),
                    tr(
                        "For text you send to others",
                        "Cho chữ bạn viết để gửi người khác",
                    ),
                    cx,
                )
                .child(self.list(Field::ReplaceInto)),
            )
            .child(
                self.row(
                    tr("Keep line breaks", "Giữ xuống dòng"),
                    tr(
                        "These three apply to AI providers only",
                        "Ba mục này chỉ áp dụng cho provider AI",
                    ),
                    cx,
                )
                .child(self.switch(
                    "lines",
                    |config| config.keep.lines,
                    |config, on| config.keep.lines = on,
                    cx,
                )),
            )
            .child(
                self.row(tr("Keep links", "Giữ link"), "", cx)
                    .child(self.switch(
                        "links",
                        |config| config.keep.links,
                        |config, on| config.keep.links = on,
                        cx,
                    )),
            )
            .child(
                self.row(tr("Keep code", "Giữ mã nguồn"), "", cx)
                    .child(self.switch(
                        "code",
                        |config| config.keep.code,
                        |config, on| config.keep.code = on,
                        cx,
                    )),
            )
    }

    fn smart(&self, cx: &mut Context<Self>) -> Div {
        let smart = &self.config.smart;
        page()
            .child(
                self.row(
                    tr("Use it when replacing", "Bật khi dịch thay thế"),
                    tr(
                        "Needs an AI provider that is on. Reading does not use it",
                        "Cần một provider AI đang bật. Dịch để đọc thì không dùng",
                    ),
                    cx,
                )
                .child(self.switch(
                    "smart",
                    |config| config.smart.on,
                    |config, on| config.smart.on = on,
                    cx,
                )),
            )
            .child(
                self.row(tr("Style", "Kiểu"), "", cx)
                    .child(self.list(Field::Style)),
            )
            .child(
                self.row(tr("Tone", "Giọng văn"), "", cx)
                    .child(self.list(Field::Tone)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .pt_3()
                    .pb_2()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .child(tr("Prompt of this style", "Prompt của kiểu này")),
                    )
                    .child(
                        Button::new("reset")
                            .label(tr("Reset", "Về mặc định"))
                            .ghost()
                            .xsmall()
                            .disabled(!smart.prompts.contains_key(&smart.style))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.typing = None;
                                this.change(|config| config.smart.set_prompt(""), cx);
                                this.show_values(window, cx);
                            })),
                    ),
            )
            .child(Textarea::new(&self.prompt).h(px(PROMPT_HEIGHT)))
            .child(
                div()
                    .pt_1p5()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(
                        "sdich adds the language, the tone and the parts to keep.",
                        "sdich tự thêm ngôn ngữ đích, giọng văn và các phần cần giữ nguyên.",
                    )),
            )
    }

    fn appearance(&self, cx: &mut Context<Self>) -> Div {
        page()
            .child(
                self.row(
                    tr("Display language", "Ngôn ngữ hiển thị"),
                    tr(
                        "Does not change what texts are translated to",
                        "Không đổi ngôn ngữ dịch",
                    ),
                    cx,
                )
                .child(self.list(Field::Language)),
            )
            .child(
                self.row(tr("Colours", "Màu sắc"), "", cx)
                    .child(self.list(Field::Theme)),
            )
            .child(
                self.row(tr("Icon size", "Cỡ icon"), "", cx)
                    .child(self.list(Field::IconSize)),
            )
            .child(
                self.row(tr("Motion effects", "Hiệu ứng chuyển động"), "", cx)
                    .child(self.switch(
                        "motion",
                        |config| config.motion,
                        |config, on| config.motion = on,
                        cx,
                    )),
            )
    }

    fn about(&self, cx: &App) -> Div {
        let facts = [
            (tr("Version", "Phiên bản"), env!("CARGO_PKG_VERSION")),
            (tr("Author", "Tác giả"), env!("CARGO_PKG_AUTHORS")),
            (tr("Licence", "Giấy phép"), env!("CARGO_PKG_LICENSE")),
        ];
        page()
            .children(facts.map(|(name, fact)| {
                self.row(name, "", cx)
                    .child(div().text_sm().child(fact))
            }))
            .child(
                div()
                    .pt_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(
                        "Text goes to a provider only when you ask for a translation. The log holds \
                         no text. Keys are in the system keyring.",
                        "Chữ chỉ được gửi tới provider khi bạn yêu cầu dịch. Log không ghi nội \
                         dung. Key nằm trong keyring của máy.",
                    )),
            )
    }

    fn side(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (chosen, hover, dim) = (theme.muted, theme.accent, theme.muted_foreground);
        div()
            .w(px(SIDE_WIDTH))
            .flex_none()
            .h_full()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .border_r_1()
            .border_color(theme.border)
            .children(Page::ALL.map(|page| {
                div()
                    .id(page.id())
                    .px_2p5()
                    .py_1p5()
                    .rounded(px(6.0))
                    .text_sm()
                    .cursor_pointer()
                    .map(|item| {
                        if page == self.page {
                            item.bg(chosen)
                        } else {
                            item.text_color(dim).hover(|item| item.bg(hover))
                        }
                    })
                    .child(page.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_typed(cx);
                        this.page = page;
                        this.message = None;
                        cx.notify();
                    }))
            }))
    }
}

/// The rows of one page.
/// The first choice for the colours.
fn system_colours() -> &'static str {
    #[cfg(windows)]
    return tr("Follow Windows", "Theo Windows");
    #[cfg(target_os = "macos")]
    return tr("Follow macOS", "Theo macOS");
    #[cfg(target_os = "linux")]
    if sdich_platform::plasma::is_session() {
        tr("Follow KDE", "Theo KDE")
    } else {
        tr("Follow Omarchy", "Theo Omarchy")
    }
}

fn page() -> Div {
    div().flex().flex_col()
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = match self.page {
            Page::General => self.general(cx),
            Page::Translation => self.translation(cx),
            Page::Smart => self.smart(cx),
            Page::Hotkeys => page().child(self.hotkeys.clone()),
            Page::Appearance => self.appearance(cx),
            Page::About => self.about(cx),
        };
        let theme = cx.theme();
        let problem = self.setup_problem.clone().map(Err);
        let message = match self.page {
            Page::Hotkeys => &self.hotkeys.read(cx).message,
            Page::General if problem.is_some() => &problem,
            _ => &self.message,
        };
        let (message, colour) = match message {
            None => (
                tr("Changes are saved at once.", "Thay đổi được lưu ngay."),
                theme.muted_foreground,
            ),
            Some(Ok(())) => (tr("Saved", "Đã lưu"), theme.success),
            Some(Err(reason)) => (reason.as_str(), theme.danger),
        };
        let message = div()
            .pt_2()
            .text_xs()
            .text_color(colour)
            .child(SharedString::from(message.to_string()));
        let content = div()
            .size_full()
            .overflow_y_scrollbar()
            .px_4()
            .py_2()
            .child(rows)
            // Nothing on that page can change.
            .when(self.page != Page::About, |page| page.child(message));
        div().size_full().flex().child(self.side(cx)).child(
            div()
                // Each page has its own scroll position.
                .id(self.page.id())
                .flex_1()
                .min_w_0()
                .h_full()
                .child(content),
        )
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI has a `test` macro of its own.
    use super::{classes, toggle_pack};

    #[test]
    fn typed_classes_are_split_and_trimmed() {
        assert_eq!(classes(" kitty, code ,,\nfoot"), ["kitty", "code", "foot"]);
        assert!(classes(" , ").is_empty());
    }

    #[test]
    fn one_ocr_language_always_stays() {
        assert_eq!(toggle_pack("eng", "vie"), "eng+vie");
        assert_eq!(toggle_pack("eng+vie", "eng"), "vie");
        assert_eq!(toggle_pack("vie", "vie"), "vie");
    }
}
