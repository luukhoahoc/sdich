//! The providers tab: keys found on this machine, the chain, and the key pool of each provider.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::detect::{self, Found, LocalServer};
use sdich_core::paths;
use sdich_core::pool::KeyState;
use sdich_core::provider::{self, Failure, Kind, ModelList};
use sdich_core::translator::{ProviderView, Translator};
use serde_json::{Value, json};

use crate::choice::{Choice, Choices};
use crate::text::{self, tr};

struct Message {
    text: String,
    good: bool,
}

/// The models of the provider whose form is open.
enum Models {
    /// The provider has none, or needs a key first.
    None,
    Loading,
    Ready {
        list: Entity<Choices>,
        _chosen: Subscription,
    },
    Failed(String),
}

/// What a model list depends on. It is loaded again when one of these changes.
type ModelSource = (&'static str, String, Vec<String>);

pub struct ProvidersView {
    translator: Arc<Translator>,
    list: Vec<ProviderView>,
    found: Vec<Found>,
    servers: Vec<LocalServer>,
    /// The provider whose form is open.
    open: Option<&'static str>,
    key_input: Entity<InputState>,
    url_input: Entity<InputState>,
    /// Only used when the list of models cannot be loaded.
    model_input: Entity<InputState>,
    models: Models,
    models_of: Option<ModelSource>,
    /// The last result for a provider (`groq`) or a key (`groq/k1`).
    messages: HashMap<String, Message>,
}

fn key_hint() -> &'static str {
    tr("Paste an API key", "Dán API key")
}

fn model_hint() -> &'static str {
    tr(
        "Model name (empty: automatic)",
        "Tên model (để trống: tự chọn)",
    )
}

impl ProvidersView {
    pub fn new(translator: Arc<Translator>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            list: translator.providers(),
            translator,
            found: Vec::new(),
            servers: Vec::new(),
            open: None,
            key_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder(key_hint())
            }),
            url_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("http://127.0.0.1:11434/v1")),
            model_input: cx.new(|cx| InputState::new(window, cx).placeholder(model_hint())),
            models: Models::None,
            models_of: None,
            messages: HashMap::new(),
        }
    }

    /// Follows the language of the interface.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.key_input.update(cx, |input, cx| {
            input.set_placeholder(key_hint(), window, cx)
        });
        self.model_input.update(cx, |input, cx| {
            input.set_placeholder(model_hint(), window, cx)
        });
    }

    /// Looks for keys that are not in a pool yet.
    pub fn detect(&mut self, cx: &mut Context<Self>) {
        self.list = self.translator.providers();
        cx.spawn(async move |this, cx| {
            let (keys, servers) = cx
                .background_spawn(async {
                    let keys = detect::keys(&paths::home(), std::env::vars());
                    (keys, detect::local_servers())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.found = keys;
                this.servers = servers;
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs blocking work and shows its result next to `slot`.
    fn run(
        &mut self,
        slot: String,
        work: impl FnOnce(&Translator) -> Result<String, String> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = Message {
            text: "…".into(),
            good: true,
        };
        self.messages.insert(slot.clone(), message);
        cx.notify();
        let translator = self.translator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async move { work(&translator) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let good = result.is_ok();
                let (Ok(text) | Err(text)) = result;
                this.messages.insert(slot, Message { text, good });
                this.list = this.translator.providers();
                this.load_models(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Loads the models for the open form, unless the list that is shown still fits.
    fn load_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self
            .open
            .and_then(|open| self.list.iter().find(|view| view.id == open))
            .filter(|view| view.kind == Kind::OpenAi)
            .filter(|view| {
                if view.local {
                    !view.base_url.is_empty()
                } else {
                    !view.keys.is_empty()
                }
            })
            .map(|view| {
                let keys = view.keys.iter().map(|key| key.id.clone()).collect();
                (view.id, view.base_url.clone(), keys)
            });
        if source == self.models_of {
            return;
        }
        self.models_of = source.clone();
        let Some(source) = source else {
            self.models = Models::None;
            return;
        };
        self.models = Models::Loading;
        let translator = self.translator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let provider = source.0;
            let offered = cx
                .background_spawn(async move { translator.models(provider) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // The user may have opened another form in the meantime.
                if this.models_of.as_ref() == Some(&source) {
                    this.show_models(provider, offered, window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn chosen_model(&self, provider: &str) -> Option<String> {
        self.translator
            .config()
            .providers
            .get(provider)
            .and_then(|entry| entry.model.clone())
    }

    fn show_models(
        &mut self,
        provider: &'static str,
        offered: Result<ModelList, Failure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offered = match offered {
            Ok(offered) if !offered.names.is_empty() => offered,
            Ok(_) => {
                self.models = Models::Failed(
                    tr(
                        "the provider offers no chat model",
                        "provider không có model chat nào",
                    )
                    .into(),
                );
                return;
            }
            Err(failure) => {
                self.models = Models::Failed(text::failure(&failure));
                return;
            }
        };
        let chosen = self.chosen_model(provider).unwrap_or_default();
        let automatic = match offered.automatic {
            Some(name) => format!("{} ({name})", tr("Automatic", "Tự chọn")),
            None => tr(
                "Automatic (no free model found)",
                "Tự chọn (không có model miễn phí)",
            )
            .into(),
        };
        let mut choices = vec![Choice::new(automatic, "")];
        if !chosen.is_empty() && !offered.names.contains(&chosen) {
            choices.push({
                let missing = tr("not in the list", "không có trong danh sách");
                Choice::new(format!("{chosen} ({missing})"), &chosen)
            });
        }
        choices.extend(offered.names.iter().map(|name| Choice::new(name, name)));
        let list = cx.new(|cx| {
            let mut list =
                SelectState::new(SearchableVec::new(choices), None, window, cx).searchable(true);
            list.set_selected_value(&chosen, window, cx);
            list
        });
        let subscription = cx.subscribe_in(
            &list,
            window,
            move |this, _, event: &SelectEvent<SearchableVec<Choice>>, window, cx| {
                let SelectEvent::Confirm(Some(name)) = event else {
                    return;
                };
                this.save_model(provider, name.clone(), window, cx);
            },
        );
        self.models = Models::Ready {
            list,
            _chosen: subscription,
        };
    }

    /// An empty name means automatic.
    fn save_model(
        &mut self,
        provider: &'static str,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = Some(name.trim().to_string()).filter(|name| !name.is_empty());
        self.run(
            provider.into(),
            move |translator| {
                translator
                    .update(|config| {
                        config.providers.entry(provider.into()).or_default().model = model;
                    })
                    .map(|()| tr("model saved", "đã lưu model").into())
                    .map_err(|error| error.to_string())
            },
            window,
            cx,
        );
    }

    pub fn status(&self, cx: &App) -> Value {
        let (state, chosen) = match &self.models {
            Models::None => ("none", None),
            Models::Loading => ("loading", None),
            Models::Ready { list, .. } => ("ready", list.read(cx).selected_value().cloned()),
            Models::Failed(reason) => (reason.as_str(), None),
        };
        json!({
            "open": self.open, "models": state, "chosen": chosen, "found": self.found.len(),
        })
    }

    fn add_key(
        &mut self,
        provider: &'static str,
        secret: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run(
            provider.into(),
            move |translator| match translator.add_key(provider, &secret) {
                Ok(()) => {
                    let added = tr("added", "đã thêm");
                    Ok(format!("{added} …{}", sdich_core::tail(secret.trim())))
                }
                Err(error) => Err(error.to_string()),
            },
            window,
            cx,
        );
    }

    fn toggle_form(&mut self, view: &ProviderView, window: &mut Window, cx: &mut Context<Self>) {
        self.open = (self.open != Some(view.id)).then_some(view.id);
        let model = self.chosen_model(view.id).unwrap_or_default();
        for (input, value) in [
            (&self.key_input, String::new()),
            (&self.url_input, view.base_url.clone()),
            (&self.model_input, model),
        ] {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        // Opening the form again is the way to retry a list that failed.
        self.models_of = None;
        self.load_models(window, cx);
        cx.notify();
    }

    fn save_url(&mut self, provider: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url_input.read(cx).value().trim().to_string();
        let url = Some(url).filter(|url| !url.is_empty());
        self.run(
            provider.into(),
            move |translator| {
                let saved = translator.update(|config| {
                    let usable = url.is_some() || provider != "custom";
                    // The usual address is not stored, so a later version can change it.
                    let usual = provider::preset(provider).map(|preset| preset.base_url);
                    config
                        .providers
                        .entry(provider.into())
                        .or_default()
                        .base_url = url.filter(|url| Some(url.as_str()) != usual);
                    if usable {
                        config.enable(provider);
                    }
                });
                saved
                    .map(|()| tr("saved", "đã lưu").into())
                    .map_err(|error| error.to_string())
            },
            window,
            cx,
        );
    }

    fn message(&self, slot: &str, cx: &App) -> Option<Div> {
        let message = self.messages.get(slot)?;
        let colour = if message.good {
            cx.theme().success
        } else {
            cx.theme().danger
        };
        Some(
            div()
                .text_xs()
                .text_color(colour)
                .child(SharedString::from(message.text.clone())),
        )
    }

    fn found_section(&self, cx: &mut Context<Self>) -> Option<Div> {
        let new_keys: Vec<&Found> = self
            .found
            .iter()
            .filter(|found| {
                !self.list.iter().any(|view| {
                    view.id == found.provider && view.keys.iter().any(|key| key.tail == found.tail)
                })
            })
            .collect();
        // Also a server that an earlier version set up as the custom provider.
        let in_use = |server: &LocalServer| {
            self.list.iter().any(|view| {
                view.position.is_some()
                    && (view.id == server.provider || view.base_url == server.base_url)
            })
        };
        let servers: Vec<&LocalServer> = self
            .servers
            .iter()
            .filter(|server| !in_use(server))
            .collect();
        if new_keys.is_empty() && servers.is_empty() {
            return None;
        }
        let dim = cx.theme().muted_foreground;
        let row = |name: String, from: String| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().child(name))
                .child(div().flex_1().text_xs().text_color(dim).child(from))
        };
        let mut section = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().muted)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr("Found on this machine", "Tìm thấy trên máy này")),
            );
        for (index, found) in new_keys.into_iter().enumerate() {
            let (provider, secret) = (found.provider, found.secret.clone());
            section = section.child(
                row(
                    format!("{} …{}", found.provider_name, found.tail),
                    format!("{} ({})", found.source, found.name),
                )
                .child(
                    Button::new(("import", index))
                        .label(tr("Import", "Thêm vào"))
                        .small()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_key(provider, secret.clone(), window, cx);
                        })),
                ),
            );
        }
        for (index, server) in servers.into_iter().enumerate() {
            let provider = server.provider;
            section = section.child(
                row(server.name.into(), server.base_url.into()).child(
                    Button::new((provider, index))
                        .label(tr("Turn on", "Bật"))
                        .small()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run(
                                provider.into(),
                                move |translator| {
                                    let saved = translator.update(|config| config.enable(provider));
                                    saved
                                        .map(|()| tr("turned on", "đã bật").into())
                                        .map_err(|error| error.to_string())
                                },
                                window,
                                cx,
                            );
                        })),
                ),
            );
        }
        Some(section.child(div().text_xs().text_color(dim).child(tr(
            "Only the last 4 characters are shown. Nothing is stored until you press Import.",
            "Chỉ hiện 4 ký tự cuối. Chưa lưu gì cho tới khi bạn bấm Thêm vào.",
        ))))
    }

    fn keys(&self, view: &ProviderView, cx: &mut Context<Self>) -> Vec<Div> {
        let provider = view.id;
        view.keys
            .iter()
            .map(|key| {
                let slot = format!("{provider}/{}", key.id);
                let (state, colour) = match key.state {
                    KeyState::Ready => (tr("ready", "sẵn sàng").to_string(), cx.theme().success),
                    KeyState::Resting { seconds } => {
                        let resting = tr("resting", "đang nghỉ");
                        (format!("{resting} {seconds} s"), cx.theme().warning)
                    }
                    KeyState::Invalid { status } => {
                        let invalid = tr("invalid", "không hợp lệ");
                        (format!("{invalid} ({status})"), cx.theme().danger)
                    }
                };
                let (test_id, remove_id) = (key.id.clone(), key.id.clone());
                let test_slot = slot.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(30.0))
                    .child(div().text_sm().child(format!("…{}", key.tail)))
                    .child(div().text_xs().text_color(colour).child(state))
                    .children(self.message(&slot, cx))
                    .child(div().flex_1())
                    .child(
                        Button::new(SharedString::from(format!("test-{slot}")))
                            .label(tr("Test", "Thử"))
                            .xsmall()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let id = test_id.clone();
                                this.run(
                                    test_slot.clone(),
                                    move |translator| match translator.check_key(provider, &id) {
                                        Ok(()) => Ok(tr("valid (200)", "dùng được (200)").into()),
                                        Err(failure) => Err(text::failure(&failure)),
                                    },
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("remove-{slot}")))
                            .icon(IconName::Close)
                            .ghost()
                            .xsmall()
                            .tooltip(tr("Remove this key", "Xoá key này"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let id = remove_id.clone();
                                this.run(
                                    provider.into(),
                                    move |translator| match translator.remove_key(provider, &id) {
                                        Ok(()) => Ok(tr("removed", "đã xoá").into()),
                                        Err(error) => Err(error.to_string()),
                                    },
                                    window,
                                    cx,
                                );
                            })),
                    )
            })
            .collect()
    }

    fn form(&self, view: &ProviderView, cx: &mut Context<Self>) -> Div {
        let provider = view.id;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pl(px(30.0))
            .when(view.local, |form| {
                form.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&self.url_input).small()))
                        .child(
                            Button::new("save-url")
                                .label(tr("Save", "Lưu"))
                                .small()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.save_url(provider, window, cx);
                                })),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.key_input).small().mask_toggle()),
                    )
                    .child(
                        Button::new("test-new")
                            .label(tr("Test", "Thử"))
                            .small()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let secret = this.key_input.read(cx).value().to_string();
                                this.run(
                                    provider.into(),
                                    move |translator| {
                                        let secret = (!secret.trim().is_empty()).then_some(secret);
                                        match translator.check_secret(provider, secret.as_deref()) {
                                            Ok(()) => {
                                                Ok(tr("valid (200)", "dùng được (200)").into())
                                            }
                                            Err(failure) => Err(text::failure(&failure)),
                                        }
                                    },
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("add-new")
                            .label(tr("Add to pool", "Thêm key"))
                            .small()
                            .primary()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let secret = this.key_input.read(cx).value().to_string();
                                this.key_input
                                    .update(cx, |input, cx| input.set_value("", window, cx));
                                this.add_key(provider, secret, window, cx);
                            })),
                    ),
            )
            .children(self.models(provider, cx))
    }

    fn models(&self, provider: &'static str, cx: &mut Context<Self>) -> Option<Div> {
        let dim = cx.theme().muted_foreground;
        let row = div().flex().items_center().gap_2().child(
            div()
                .w(px(48.0))
                .flex_none()
                .text_sm()
                .text_color(dim)
                .child("Model"),
        );
        Some(match &self.models {
            Models::None => return None,
            Models::Loading => row.child(div().text_sm().text_color(dim).child(tr(
                "Loading the list from the provider",
                "Đang tải danh sách từ provider",
            ))),
            Models::Ready { list, .. } => row.child(
                div().flex_1().min_w_0().child(
                    Select::new(list)
                        .small()
                        .search_placeholder(tr("Search models", "Tìm model")),
                ),
            ),
            Models::Failed(reason) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    row.child(div().flex_1().child(Input::new(&self.model_input).small()))
                        .child(
                            Button::new("save-model")
                                .label(tr("Save", "Lưu"))
                                .small()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let name = this.model_input.read(cx).value().to_string();
                                    this.save_model(provider, name, window, cx);
                                })),
                        ),
                )
                .child(div().text_xs().text_color(cx.theme().danger).child(format!(
                    "{}: {reason}. {}",
                    tr("The list could not be loaded", "Không tải được danh sách"),
                    tr("Type the name of a model.", "Hãy gõ tên model."),
                ))),
        })
    }

    fn provider(&self, view: &ProviderView, cx: &mut Context<Self>) -> Div {
        let provider = view.id;
        let theme = cx.theme();
        let place = view
            .position
            .map_or("·".to_string(), |position| position.to_string());
        let detail = match (&view.model, view.key_page) {
            (Some(model), _) => model.clone(),
            (None, None) if provider == "google" => tr("no key needed", "không cần key").into(),
            (None, None) => view.base_url.clone(),
            (None, Some(_)) => String::new(),
        };
        let has_form = provider != "google";
        let is_on = view.position.is_some();
        let is_usable = match provider {
            "google" => true,
            _ if view.local => !view.base_url.is_empty(),
            _ => !view.keys.is_empty(),
        };
        let opened = view.clone();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .py_2p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(22.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .text_xs()
                            .bg(theme.muted)
                            .text_color(theme.muted_foreground)
                            .child(place),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(view.name),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(detail),
                    )
                    .children(self.message(provider, cx))
                    .child(div().flex_1())
                    .when_some(view.key_page, |row, page| {
                        row.child(
                            Button::new(SharedString::from(format!("page-{provider}")))
                                .label(tr("Get a key", "Lấy key"))
                                .icon(IconName::ExternalLink)
                                .ghost()
                                .small()
                                .on_click(move |_, _, cx| cx.open_url(page)),
                        )
                    })
                    .when(has_form, |row| {
                        row.child(
                            Button::new(SharedString::from(format!("form-{provider}")))
                                .label(if self.open == Some(provider) {
                                    tr("Close", "Đóng")
                                } else if view.local || !view.keys.is_empty() {
                                    tr("Set up", "Thiết lập")
                                } else {
                                    tr("Add key", "Thêm key")
                                })
                                .small()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.toggle_form(&opened, window, cx);
                                })),
                        )
                    })
                    .when(view.position.is_some_and(|position| position > 1), |row| {
                        row.child(
                            Button::new(SharedString::from(format!("first-{provider}")))
                                .label(tr("Use first", "Ưu tiên"))
                                .small()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.change_chain(provider, true, window, cx);
                                })),
                        )
                    })
                    // Without a key there is nothing to turn on; adding one turns it on.
                    .when(is_on || is_usable, |row| {
                        row.child(
                            Switch::new(SharedString::from(format!("power-{provider}")))
                                .checked(is_on)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.change_chain(provider, false, window, cx);
                                })),
                        )
                    }),
            )
            .children(self.keys(view, cx))
            .when(self.open == Some(provider), |row| {
                row.child(self.form(view, cx))
            })
    }

    /// Moves a provider to the front, or turns it on or off.
    fn change_chain(
        &mut self,
        provider: &'static str,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on = self
            .list
            .iter()
            .any(|view| view.id == provider && view.position.is_some());
        self.run(
            provider.into(),
            move |translator| {
                let saved = translator.update(|config| match (first, on) {
                    (true, _) => config.use_first(provider),
                    (false, true) => config.disable(provider),
                    (false, false) => config.enable(provider),
                });
                saved
                    .map(|()| String::new())
                    .map_err(|error| error.to_string())
            },
            window,
            cx,
        );
    }
}

impl Render for ProvidersView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The chain comes first, in its order.
        let mut list: Vec<&ProviderView> = self.list.iter().collect();
        list.sort_by_key(|view| view.position.unwrap_or(usize::MAX));
        let chain: Vec<&str> = list
            .iter()
            .filter(|view| view.position.is_some())
            .map(|view| view.name)
            .collect();
        let session_only = !self.translator.keys_are_persistent();
        div()
            .id("providers")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .when(session_only, |page| {
                page.child(div().text_sm().text_color(cx.theme().warning).child(tr(
                    "No keyring is available. Keys are kept until sdich stops.",
                    "Máy không có keyring. Key chỉ được giữ tới khi sdich tắt.",
                )))
            })
            .children(self.found_section(cx))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{}: {}. {}",
                        tr("Order", "Thứ tự"),
                        chain.join(" → "),
                        tr(
                            "When a provider cannot answer, the next one does.",
                            "Provider nào không trả lời được thì tới provider kế tiếp.",
                        ),
                    )),
            )
            .children(
                list.into_iter()
                    .map(|view| self.provider(view, cx))
                    .collect::<Vec<_>>(),
            )
    }
}
