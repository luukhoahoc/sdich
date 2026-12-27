//! The hotkeys page of the settings: two lists per action, one for the modifiers and one for the key.

use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::*;
use serde_json::{Value, json};

use crate::choice::{Choice, Choices};
use crate::hotkeys::{self, COMMANDS, Hotkeys, Keys, MODIFIERS};
use crate::settings::NAME_WIDTH;
use crate::text::tr;

const MODIFIERS_WIDTH: f32 = 150.0;
const KEY_WIDTH: f32 = 84.0;

/// Digits are left out: Hyprland configs often bind them by key code, so a conflict would not show.
fn letters() -> impl Iterator<Item = String> {
    let letters = ('A'..='Z').map(String::from);
    letters.chain((1..=12).map(|number| format!("F{number}")))
}

struct Row {
    command: &'static str,
    modifiers: Entity<Choices>,
    key: Entity<Choices>,
}

pub struct HotkeysView {
    keys: Keys,
    rows: Vec<Row>,
    hotkeys: Hotkeys,
    has_file: bool,
    /// A change runs. The next one waits until the desktop has it.
    busy: bool,
    pub message: Option<Result<(), String>>,
    _picks: Vec<Subscription>,
}

/// The two list values for keys that the lists offer.
fn offered(written: &str) -> Option<(String, String)> {
    let (mods, key) = hotkeys::split(written)?;
    let (name, _) = MODIFIERS.into_iter().find(|(_, bits)| *bits == mods)?;
    letters()
        .any(|other| other == key)
        .then(|| (name.to_string(), key))
}

impl HotkeysView {
    pub fn new(keys: Keys, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut picks = Vec::new();
        let rows = COMMANDS
            .into_iter()
            .enumerate()
            .map(|(at, command)| {
                let mut list = |choices: Vec<Choice>, is_key: bool| {
                    let list = cx.new(|cx| {
                        SelectState::new(SearchableVec::new(choices), None, window, cx)
                            .searchable(is_key)
                    });
                    picks.push(cx.subscribe_in(
                        &list,
                        window,
                        move |this: &mut Self,
                              _,
                              event: &SelectEvent<SearchableVec<Choice>>,
                              window,
                              cx| {
                            if let SelectEvent::Confirm(Some(value)) = event {
                                this.pick(at, value.clone(), is_key, window, cx);
                            }
                        },
                    ));
                    list
                };
                let modifiers = MODIFIERS.map(|(name, _)| Choice::new(name, name)).to_vec();
                let letters = letters().map(|key| Choice::new(key.clone(), key)).collect();
                Row {
                    command,
                    modifiers: list(modifiers, false),
                    key: list(letters, true),
                }
            })
            .collect();
        Self {
            keys,
            rows,
            hotkeys: Hotkeys::default(),
            has_file: true,
            busy: false,
            message: None,
            _picks: picks,
        }
    }

    /// Reads the file again. People edit it too.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.message = None;
        self.read(window, cx);
    }

    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.keys.read();
        self.has_file = found.is_some();
        self.hotkeys = found.unwrap_or_default();
        for row in &self.rows {
            let (modifiers, key) = self
                .hotkeys
                .of(row.command)
                .and_then(offered)
                .unwrap_or_default();
            for (list, value) in [(&row.modifiers, modifiers), (&row.key, key)] {
                list.update(cx, |list, cx| list.set_selected_value(&value, window, cx));
            }
        }
        cx.notify();
    }

    fn pick(
        &mut self,
        at: usize,
        value: String,
        is_key: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = &self.rows[at];
        let other = if is_key { &row.modifiers } else { &row.key };
        // An action without a hotkey needs both lists.
        let Some(other) = other.read(cx).selected_value().cloned() else {
            return;
        };
        let keys = if is_key {
            format!("{other} + {value}")
        } else {
            format!("{value} + {other}")
        };
        if self.busy || self.hotkeys.of(row.command) == Some(keys.as_str()) {
            return;
        }
        self.busy = true;
        self.message = None;
        cx.notify();
        let (command, owner) = (row.command, self.keys.clone());
        cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_spawn(async move { owner.change(command, &keys) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = false;
                this.message = Some(done);
                // Shows the old keys again after a refusal.
                this.read(window, cx);
            });
        })
        .detach();
    }

    pub fn status(&self) -> Value {
        let keys: serde_json::Map<String, Value> = self
            .hotkeys
            .0
            .iter()
            .map(|(keys, command)| (command.to_string(), json!(keys)))
            .collect();
        let error = self.message.as_ref().and_then(|done| done.as_ref().err());
        json!({ "keys": keys, "busy": self.busy, "error": error })
    }

    fn row(&self, row: &Row, cx: &App) -> Div {
        let theme = cx.theme();
        let written = self.hotkeys.of(row.command);
        let by_hand = written.filter(|keys| offered(keys).is_none());
        let line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .py_2p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(NAME_WIDTH))
                    .text_sm()
                    .child(hotkeys::name(row.command)),
            );
        if let Some(keys) = by_hand {
            let edited = tr("edited by hand", "sửa tay");
            return line.child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!("{keys} ({edited})")),
            );
        }
        let list = |list: &Entity<Choices>, width| {
            div()
                .w(px(width))
                .flex_none()
                .child(Select::new(list).small().disabled(self.busy))
        };
        line.child(
            div()
                .flex()
                .gap_2()
                .child(list(&row.modifiers, MODIFIERS_WIDTH))
                .child(list(&row.key, KEY_WIDTH)),
        )
    }
}

impl Render for HotkeysView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.has_file {
            return div()
                .py_2p5()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(tr(
                    "No hotkeys yet. Run: sdich setup hyprland --write",
                    "Chưa có phím tắt. Chạy: sdich setup hyprland --write",
                ));
        }
        div()
            .flex()
            .flex_col()
            .children(self.rows.iter().map(|row| self.row(row, cx)))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::offered;

    #[test]
    fn only_keys_from_the_lists_can_be_picked() {
        let pair = |mods: &str, key: &str| Some((mods.to_string(), key.to_string()));
        assert_eq!(offered("ALT + SUPER + d"), pair("SUPER + ALT", "D"));
        assert_eq!(offered("CTRL + ALT + F5"), pair("CTRL + ALT", "F5"));
        assert_eq!(offered("SUPER + slash"), None);
        assert_eq!(offered("SUPER + CTRL + ALT + D"), None);
    }
}
