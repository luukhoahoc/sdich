//! The settings tab. Every change is saved at once.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::config::Config;
use sdich_core::translator::Translator;
use sdich_core::{lang, ocr, paths};
use serde_json::{Value, json};

use crate::choice::{Choice, Choices};
use crate::daemon::Daemon;

/// How long typing must stop before the text is saved.
const TYPING_PAUSE: Duration = Duration::from_millis(400);
/// Commands and what they do, in the order of the setup file.
const ACTIONS: &[(&str, &str)] = &[
    ("selection", "Translate the selection"),
    ("replace", "Replace the selection"),
    ("input", "Open this window"),
    ("ocr", "Translate a screen region"),
];

pub struct SettingsView {
    daemon: WeakEntity<Daemon>,
    translator: Arc<Translator>,
    config: Config,
    target: Entity<Choices>,
    second: Entity<Choices>,
    never_in: Entity<InputState>,
    /// Installed Tesseract packs.
    packs: Vec<String>,
    hotkeys: Vec<(String, &'static str)>,
    message: Option<Result<(), String>>,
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

/// The keys in `sdich.lua`, with what they do.
fn hotkeys(lua: &str) -> Vec<(String, &'static str)> {
    let binds = lua
        .lines()
        .filter_map(|line| line.trim().strip_prefix("hl.bind(\"")?.split_once('"'));
    binds
        .filter_map(|(keys, rest)| {
            let command = rest.split_once("\"sdich ")?.1.split_once('"')?.0;
            let action = ACTIONS.iter().find(|(name, _)| *name == command)?;
            Some((keys.to_string(), action.1))
        })
        .collect()
}

fn read_hotkeys(dir: &Path) -> Vec<(String, &'static str)> {
    let lua = std::fs::read_to_string(dir.join("sdich.lua"));
    hotkeys(&lua.unwrap_or_default())
}

impl SettingsView {
    pub fn new(
        daemon: WeakEntity<Daemon>,
        translator: Arc<Translator>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut languages = || {
            let choices: Vec<Choice> = lang::LANGUAGES
                .iter()
                .map(|(code, name)| Choice::new(*name, *code))
                .collect();
            cx.new(|cx| {
                SelectState::new(SearchableVec::new(choices), None, window, cx).searchable(true)
            })
        };
        let (target, second) = (languages(), languages());
        let never_in = cx.new(|cx| InputState::new(window, cx).placeholder("kitty, code"));
        type Chosen = SelectEvent<SearchableVec<Choice>>;
        let changes = vec![
            cx.subscribe_in(&target, window, |this, _, event: &Chosen, window, cx| {
                if let SelectEvent::Confirm(Some(code)) = event {
                    let code = code.clone();
                    this.change(move |config| config.set_target(&code), cx);
                    this.show_languages(window, cx);
                }
            }),
            cx.subscribe_in(&second, window, |this, _, event: &Chosen, window, cx| {
                if let SelectEvent::Confirm(Some(code)) = event {
                    let code = code.clone();
                    this.change(move |config| config.set_second(&code), cx);
                    this.show_languages(window, cx);
                }
            }),
            cx.subscribe(&never_in, |this, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    // Not tied to the window, so text typed just before closing it is saved.
                    this.typing = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(TYPING_PAUSE).await;
                        let _ = this.update(cx, Self::save_never_in);
                    }));
                }
                InputEvent::Blur | InputEvent::PressEnter { .. } => this.save_never_in(cx),
                _ => {}
            }),
        ];
        Self {
            daemon,
            config: translator.config(),
            translator,
            target,
            second,
            never_in,
            packs: Vec::new(),
            hotkeys: Vec::new(),
            message: None,
            saving: None,
            typing: None,
            _changes: changes,
        }
    }

    /// Shows the settings as they are now. The command line can change them too.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config = self.translator.config();
        self.message = None;
        self.show_languages(window, cx);
        let never_in = self.config.icon_never_in.join(", ");
        self.never_in
            .update(cx, |input, cx| input.set_value(never_in, window, cx));
        cx.spawn(async move |this, cx| {
            let (packs, hotkeys) = cx
                .background_spawn(async {
                    (ocr::installed(), read_hotkeys(&paths::hypr_config_dir()))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.packs = packs;
                this.hotkeys = hotkeys;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn show_languages(&self, window: &mut Window, cx: &mut Context<Self>) {
        for (list, code) in [
            (&self.target, &self.config.target),
            (&self.second, &self.config.second),
        ] {
            list.update(cx, |list, cx| list.set_selected_value(code, window, cx));
        }
    }

    fn save_never_in(&mut self, cx: &mut Context<Self>) {
        self.typing = None;
        let wanted = classes(&self.never_in.read(cx).value());
        if wanted != self.config.icon_never_in {
            self.change(move |config| config.icon_never_in.clone_from(&wanted), cx);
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
                    .update(cx, |daemon, cx| daemon.follow_selection(cx));
                cx.notify();
            });
        }));
    }

    pub fn status(&self) -> Value {
        json!({
            "saved": matches!(self.message, Some(Ok(()))),
            "packs": self.packs,
            "hotkeys": self.hotkeys.len(),
        })
    }

    fn row(&self, name: &'static str, hint: &'static str, cx: &App) -> Div {
        div()
            .flex()
            .items_center()
            .gap_4()
            .py_2p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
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
        let missing = chosen
            .iter()
            .filter(|pack| !self.packs.iter().any(|other| other == *pack))
            .map(|pack| (pack.to_string(), format!("{pack} (not installed)")));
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

    fn hotkey_list(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let list = div().flex().flex_col().gap_1().text_xs();
        if self.hotkeys.is_empty() {
            return list
                .text_color(theme.muted_foreground)
                .child("None yet. Run: sdich setup hyprland --write");
        }
        list.children(self.hotkeys.iter().map(|(keys, action)| {
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(div().text_color(theme.muted_foreground).child(*action))
                .child(
                    div()
                        .px_1p5()
                        .rounded(px(4.0))
                        .bg(theme.muted)
                        .child(SharedString::from(keys.clone())),
                )
        }))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = || div().w(px(260.0)).flex_none();
        let icon = self.config.icon;
        let message = match &self.message {
            None => ("Changes are saved at once.", cx.theme().muted_foreground),
            Some(Ok(())) => ("Saved", cx.theme().success),
            Some(Err(reason)) => (reason.as_str(), cx.theme().danger),
        };
        let message = div()
            .pt_2()
            .text_xs()
            .text_color(message.1)
            .child(SharedString::from(message.0.to_string()));
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .py_2()
            .flex()
            .flex_col()
            .child(
                self.row("Translate to", "", cx)
                    .child(field().child(Select::new(&self.target).small())),
            )
            .child(
                self.row(
                    "Second language",
                    "Used when the text is already in the first one",
                    cx,
                )
                .child(field().child(Select::new(&self.second).small())),
            )
            .child(
                self.row(
                    "Show an icon beside selected text",
                    "Nothing is sent before you click it",
                    cx,
                )
                .child(Switch::new("icon").checked(icon).on_click(cx.listener(
                    |this, on: &bool, _, cx| {
                        let on = *on;
                        this.change(move |config| config.icon = on, cx);
                    },
                ))),
            )
            .when(icon, |page| {
                page.child(
                    self.row(
                        "Never show it in",
                        "Window classes, separated by commas",
                        cx,
                    )
                    .child(field().child(Input::new(&self.never_in).small())),
                )
            })
            .child(
                self.row(
                    "Languages in pictures",
                    "Tesseract packs on this machine",
                    cx,
                )
                .child(self.ocr_packs(cx)),
            )
            .child(
                self.row("Hotkeys", "Change them in ~/.config/hypr/sdich.lua", cx)
                    .child(self.hotkey_list(cx)),
            )
            .child(message)
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI has a `test` macro of its own.
    use super::{classes, hotkeys, toggle_pack};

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

    #[test]
    fn hotkeys_come_from_the_setup_file() {
        let lua = r#"-- hl.bind("SUPER + Q", hl.dsp.exec_cmd("sdich input"))
hl.bind("SUPER + D", hl.dsp.exec_cmd("sdich selection"), { description = "x" })
hl.bind("SUPER + E", hl.dsp.exec_cmd("other tool"))"#;
        assert_eq!(
            hotkeys(lua),
            [("SUPER + D".to_string(), "Translate the selection")]
        );
    }
}
