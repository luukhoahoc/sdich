//! The providers tab: keys found on this machine, the chain, and the key pool of each provider.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdich_core::detect::{self, Found, LocalServer};
use sdich_core::paths;
use sdich_core::pool::KeyState;
use sdich_core::provider;
use sdich_core::translator::{ProviderView, Translator};

struct Message {
    text: String,
    good: bool,
}

pub struct ProvidersView {
    translator: Arc<Translator>,
    list: Vec<ProviderView>,
    found: Vec<Found>,
    servers: Vec<LocalServer>,
    /// The provider whose form is open.
    open: Option<&'static str>,
    key_input: Entity<InputState>,
    url_input: Entity<InputState>,
    model_input: Entity<InputState>,
    /// The last result for a provider (`groq`) or a key (`groq/k1`).
    messages: HashMap<String, Message>,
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
                    .placeholder("Paste an API key")
            }),
            url_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("http://127.0.0.1:11434/v1")),
            model_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Model (empty: automatic)")),
            messages: HashMap::new(),
        }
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
        cx: &mut Context<Self>,
    ) {
        let message = Message {
            text: "…".into(),
            good: true,
        };
        self.messages.insert(slot.clone(), message);
        cx.notify();
        let translator = self.translator.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { work(&translator) }).await;
            let _ = this.update(cx, |this, cx| {
                let good = result.is_ok();
                let (Ok(text) | Err(text)) = result;
                this.messages.insert(slot, Message { text, good });
                this.list = this.translator.providers();
                cx.notify();
            });
        })
        .detach();
    }

    fn add_key(&mut self, provider: &'static str, secret: String, cx: &mut Context<Self>) {
        self.run(
            provider.into(),
            move |translator| match translator.add_key(provider, &secret) {
                Ok(()) => Ok(format!("added …{}", sdich_core::tail(secret.trim()))),
                Err(error) => Err(error.to_string()),
            },
            cx,
        );
    }

    fn toggle_form(&mut self, view: &ProviderView, window: &mut Window, cx: &mut Context<Self>) {
        self.open = (self.open != Some(view.id)).then_some(view.id);
        let config = self.translator.config();
        let settings = config.providers.get(view.id);
        let url = view.base_url.clone();
        let model = settings
            .and_then(|entry| entry.model.clone())
            .unwrap_or_default();
        for (input, value) in [
            (&self.key_input, String::new()),
            (&self.url_input, url),
            (&self.model_input, model),
        ] {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        cx.notify();
    }

    fn save_settings(&mut self, provider: &'static str, local: bool, cx: &mut Context<Self>) {
        let filled = |input: &Entity<InputState>| {
            let value = input.read(cx).value().trim().to_string();
            (!value.is_empty()).then_some(value)
        };
        let (url, model) = (filled(&self.url_input), filled(&self.model_input));
        self.run(
            provider.into(),
            move |translator| {
                let saved = translator.update(|config| {
                    let entry = config.providers.entry(provider.into()).or_default();
                    entry.model = model;
                    if local {
                        let usable = url.is_some() || provider != "custom";
                        // The usual address is not stored, so a later version can change it.
                        let usual = provider::preset(provider).map(|preset| preset.base_url);
                        entry.base_url = url.filter(|url| Some(url.as_str()) != usual);
                        if usable {
                            config.enable(provider);
                        }
                    }
                });
                saved
                    .map(|()| "saved".into())
                    .map_err(|error| error.to_string())
            },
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
        let custom_url = self
            .list
            .iter()
            .find(|view| view.id == "custom")
            .map(|view| view.base_url.clone());
        let servers: Vec<&LocalServer> = self
            .servers
            .iter()
            .filter(|server| Some(&server.base_url) != custom_url.as_ref())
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
                    .child("Found on this machine"),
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
                        .label("Import")
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.add_key(provider, secret.clone(), cx);
                        })),
                ),
            );
        }
        for (index, server) in servers.into_iter().enumerate() {
            let url = server.base_url.clone();
            section = section.child(
                row(server.name.into(), server.base_url.clone()).child(
                    Button::new(("server", index))
                        .label("Use as Custom")
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let url = url.clone();
                            this.run(
                                "custom".into(),
                                move |translator| {
                                    let saved = translator.update(|config| {
                                        let entry =
                                            config.providers.entry("custom".into()).or_default();
                                        entry.base_url = Some(url);
                                        config.enable("custom");
                                    });
                                    saved
                                        .map(|()| "added".into())
                                        .map_err(|error| error.to_string())
                                },
                                cx,
                            );
                        })),
                ),
            );
        }
        Some(section.child(div().text_xs().text_color(dim).child(
            "Only the last 4 characters are shown. Nothing is stored until you press Import.",
        )))
    }

    fn keys(&self, view: &ProviderView, cx: &mut Context<Self>) -> Vec<Div> {
        let provider = view.id;
        view.keys
            .iter()
            .map(|key| {
                let slot = format!("{provider}/{}", key.id);
                let (state, colour) = match key.state {
                    KeyState::Ready => ("ready".to_string(), cx.theme().success),
                    KeyState::Resting { seconds } => {
                        (format!("resting {seconds} s"), cx.theme().warning)
                    }
                    KeyState::Invalid { status } => {
                        (format!("invalid ({status})"), cx.theme().danger)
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
                            .label("Test")
                            .xsmall()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let id = test_id.clone();
                                this.run(
                                    test_slot.clone(),
                                    move |translator| match translator.check_key(provider, &id) {
                                        Ok(()) => Ok("valid (200)".into()),
                                        Err(failure) => Err(failure.to_string()),
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("remove-{slot}")))
                            .icon(IconName::Close)
                            .ghost()
                            .xsmall()
                            .tooltip("Remove this key")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let id = remove_id.clone();
                                this.run(
                                    provider.into(),
                                    move |translator| match translator.remove_key(provider, &id) {
                                        Ok(()) => Ok("removed".into()),
                                        Err(error) => Err(error.to_string()),
                                    },
                                    cx,
                                );
                            })),
                    )
            })
            .collect()
    }

    fn form(&self, view: &ProviderView, cx: &mut Context<Self>) -> Div {
        let (provider, local) = (view.id, view.local);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pl(px(30.0))
            .when(local, |form| {
                form.child(Input::new(&self.url_input).small())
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
                            .label("Test")
                            .small()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let secret = this.key_input.read(cx).value().to_string();
                                this.run(
                                    provider.into(),
                                    move |translator| {
                                        let secret = (!secret.trim().is_empty()).then_some(secret);
                                        match translator.check_secret(provider, secret.as_deref()) {
                                            Ok(()) => Ok("valid (200)".into()),
                                            Err(failure) => Err(failure.to_string()),
                                        }
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("add-new")
                            .label("Add to pool")
                            .small()
                            .primary()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let secret = this.key_input.read(cx).value().to_string();
                                this.key_input
                                    .update(cx, |input, cx| input.set_value("", window, cx));
                                this.add_key(provider, secret, cx);
                            })),
                    ),
            )
            .when(provider != "deepl", |form| {
                form.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&self.model_input).small()))
                        .child(
                            Button::new("save")
                                .label("Save")
                                .small()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.save_settings(provider, local, cx);
                                })),
                        ),
                )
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
            (None, None) if provider == "google" => "no key needed".into(),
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
                                .label("Get a key")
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
                                    "Close"
                                } else if view.local {
                                    "Set up"
                                } else {
                                    "Add key"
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
                                .label("Use first")
                                .small()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.change_chain(provider, true, cx);
                                })),
                        )
                    })
                    // Without a key there is nothing to turn on; adding one turns it on.
                    .when(is_on || is_usable, |row| {
                        row.child(
                            Switch::new(SharedString::from(format!("power-{provider}")))
                                .checked(is_on)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.change_chain(provider, false, cx);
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
    fn change_chain(&mut self, provider: &'static str, first: bool, cx: &mut Context<Self>) {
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
                page.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().warning)
                        .child("No keyring is available. Keys are kept until sdich stops."),
                )
            })
            .children(self.found_section(cx))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "Order: {}. When every key of a provider is rate-limited, the next one answers.",
                        chain.join(" → ")
                    )),
            )
            .children(
                list.into_iter()
                    .map(|view| self.provider(view, cx))
                    .collect::<Vec<_>>(),
            )
    }
}
