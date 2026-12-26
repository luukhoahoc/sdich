//! What happens for each command. Blocking work runs on background threads.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui_kit::*;
use sdich_core::ipc::{Request, Response};
use sdich_core::theme::{self, Palette};
use sdich_core::translator::{Exhausted, Translation, Translator};
use sdich_core::{lang, ocr, paths};
use sdich_platform::hyprland::{ClickWatch, Hyprland};
use sdich_platform::placement::{Placement, Side, place};
use sdich_platform::replace::{self, Refusal};
use sdich_platform::watch::{self, Watcher};
use sdich_platform::{ActiveWindow, Monitor, capture, clipboard};
use serde_json::{Value, json};

use crate::icon::{self, Icon};
use crate::popup::{self, Phase, Popup};
use crate::style;
use crate::window::{self, MainWindow, Tab};

const THEME_CHECK: Duration = Duration::from_secs(1);
/// How long a selection must stay the same before the icon shows. One drag is many changes.
const ICON_DELAY: Duration = Duration::from_millis(250);
const ICON_LIFE: Duration = Duration::from_secs(4);
/// How often the focus is checked while the icon shows.
const FOCUS_CHECK: Duration = Duration::from_millis(200);
/// Long enough to draw one frame.
const WARM_UP: Duration = Duration::from_millis(200);
/// The class of the main window. Text selected there needs no icon.
const OWN_CLASS: &str = "sdich";

struct OpenPopup {
    window: AnyWindowHandle,
    view: Entity<Popup>,
    /// The window the text was selected in.
    origin: Option<ActiveWindow>,
    /// Closes the popup on a click outside. `None` when Hyprland cannot report clicks.
    _clicks: Option<ClickWatch>,
}

struct OpenIcon {
    window: AnyWindowHandle,
    text: String,
    scene: Scene,
}

pub struct Daemon {
    pub translator: Arc<Translator>,
    hyprland: Hyprland,
    popup: Option<OpenPopup>,
    icon: Option<OpenIcon>,
    /// Goes up with every change of the selection, so only the last one shows an icon.
    icon_generation: u64,
    /// Runs only while the icon is turned on.
    watcher: Option<Watcher>,
    main: Option<(AnyWindowHandle, Entity<MainWindow>)>,
    /// Goes up when the popup closes or changes, so a late answer is dropped.
    generation: u64,
    capturing: bool,
    palette: Palette,
    theme_task: Option<Task<()>>,
}

/// Where the pointer is and what is selected there.
struct Scene {
    text: Option<String>,
    origin: Option<ActiveWindow>,
    placement: Placement,
    icon: Placement,
    monitor: Option<Monitor>,
}

fn read_scene(hyprland: &Hyprland, with_selection: bool) -> Result<Scene> {
    let pointer = hyprland.pointer()?;
    let monitors = hyprland.monitors()?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.contains(pointer))
        .or(monitors.first())
        .cloned();
    let area = monitor.clone().unwrap_or(Monitor {
        name: String::new(),
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    });
    let origin = hyprland.active_window()?;
    let text = if with_selection {
        clipboard::selection()?
    } else {
        None
    };
    // The text belongs to this window only when the focus did not move while it was read.
    let origin = origin.filter(|before| {
        hyprland
            .active_window()
            .is_ok_and(|now| now.is_some_and(|now| now.address == before.address))
    });
    Ok(Scene {
        text,
        origin,
        placement: place(pointer, &area, popup::WIDTH, popup::MAX_HEIGHT),
        icon: place(pointer, &area, icon::SIZE, icon::SIZE),
        monitor,
    })
}

/// Copies through `wl-copy`: the popup has no keyboard focus, so Wayland would refuse its own copy.
pub fn copy(text: String, cx: &mut App) {
    cx.background_spawn(async move {
        let _ = clipboard::set_text(&text);
    })
    .detach();
}

pub async fn handle(daemon: &Entity<Daemon>, request: Request, cx: &mut AsyncApp) -> Response {
    let result = match request {
        Request::Selection => show_selection(daemon, false, cx).await,
        Request::Replace => show_selection(daemon, true, cx).await,
        Request::Ocr => {
            daemon.update(cx, |daemon, cx| daemon.capture(cx));
            Ok(Value::Null)
        }
        Request::Input => open_main(daemon, Tab::Translate, None, cx).await,
        Request::Providers => open_main(daemon, Tab::Providers, None, cx).await,
        Request::Settings => open_main(daemon, Tab::Settings, None, cx).await,
        Request::Close => {
            daemon.update(cx, |daemon, cx| daemon.close_popup(cx));
            Ok(Value::Null)
        }
        Request::Reload => {
            let translator = daemon.read_with(cx, |daemon, _| daemon.translator.clone());
            let result = cx
                .background_spawn(async move { translator.reload() })
                .await;
            daemon.update(cx, |daemon, cx| daemon.follow_selection(cx));
            result.map(|()| Value::Null)
        }
        Request::Status => Ok(daemon.read_with(cx, |daemon, cx| daemon.status(cx))),
        Request::Quit => {
            daemon.update(cx, |daemon, cx| daemon.close_popup(cx));
            // Leaves time for the answer to reach the command line and to stop watching clicks.
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                cx.update(|cx| cx.quit());
            })
            .detach();
            Ok(Value::Null)
        }
    };
    match result {
        Ok(data) => Response { ok: true, data },
        Err(error) => Response {
            ok: false,
            data: format!("{error:#}").into(),
        },
    }
}

async fn show_selection(
    daemon: &Entity<Daemon>,
    replace: bool,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let hyprland = daemon.update(cx, |daemon, cx| {
        daemon.close_icon(cx);
        daemon.hyprland.clone()
    });
    let scene = cx
        .background_spawn(async move { read_scene(&hyprland, true) })
        .await?;
    let text = scene.text.clone().unwrap_or_default();
    let same = daemon.read_with(cx, |daemon, cx| {
        daemon
            .popup
            .as_ref()
            .is_some_and(|popup| text.is_empty() || popup.view.read(cx).source == text)
    });
    daemon.update(cx, |daemon, cx| daemon.close_popup(cx));
    if same && !replace {
        return Ok(json!({ "popup": "closed" }));
    }
    let origin = scene.origin.clone();
    open_popup(daemon, text.clone(), scene, cx).await?;
    daemon.update(cx, |daemon, cx| {
        if text.is_empty() {
            daemon.set_phase(Phase::Failed("Select some text first.".into()), None, cx);
        } else {
            daemon.translate(text, if replace { Some(origin) } else { None }, cx);
        }
    });
    Ok(json!({ "popup": "open" }))
}

fn display_of(scene: &Scene, cx: &App) -> Option<DisplayId> {
    let monitor = scene.monitor.as_ref()?;
    let origin = point(px(monitor.x), px(monitor.y));
    cx.displays()
        .into_iter()
        .find(|display| display.bounds().origin == origin)
        .map(|display| display.id())
}

/// The first window prepares the GPU, which takes longer than all other work of the first icon. An
/// empty pixel does that before it is needed.
fn warm_up(cx: &mut App) -> Task<Result<()>> {
    cx.spawn(async move |cx| {
        let corner = Placement {
            left: 0.0,
            side: Side::Below,
            margin: 0.0,
            max_height: 1.0,
        };
        let options = popup::surface("sdich-warm-up", corner, size(px(1.0), px(1.0)), None);
        let window = cx
            .update(|cx| cx.open_window(options, |_, cx| cx.new(|_| EmptyView)))
            .await?;
        cx.background_executor().timer(WARM_UP).await;
        window.update(cx, |_, window, _| window.remove_window())
    })
}

/// Shows the icon when the selection stays the same for a moment, and takes it away again.
async fn offer_icon(daemon: WeakEntity<Daemon>, generation: u64, cx: &mut AsyncApp) -> Result<()> {
    cx.background_executor().timer(ICON_DELAY).await;
    let is_current = |daemon: &Daemon| daemon.icon_generation == generation;
    let (current, hyprland, config) = daemon.read_with(cx, |daemon, _| {
        let config = daemon.translator.config();
        (is_current(daemon), daemon.hyprland.clone(), config)
    })?;
    if !current {
        return Ok(());
    }
    let reader = hyprland.clone();
    let scene = cx
        .background_spawn(async move { read_scene(&reader, true) })
        .await?;
    let (Some(text), Some(origin)) = (scene.text.clone(), scene.origin.clone()) else {
        return Ok(());
    };
    let hidden = config.icon_never_in.iter().map(String::as_str);
    if !lang::is_translatable(&text)
        || hidden
            .chain([OWN_CLASS])
            .any(|class| class.eq_ignore_ascii_case(&origin.class))
        || !daemon.read_with(cx, |daemon, _| is_current(daemon))?
    {
        return Ok(());
    }
    let weak = daemon.clone();
    let window = cx.update(|cx| {
        let options = icon::options(scene.icon, display_of(&scene, cx));
        cx.open_window(options, move |_, cx| cx.new(|_| Icon { daemon: weak }))
    });
    let window: AnyWindowHandle = window.await?.into();
    let shown = daemon.update(cx, |daemon, cx| {
        if is_current(daemon) {
            daemon.icon = Some(OpenIcon {
                window,
                text,
                scene,
            });
            return true;
        }
        let _ = window.update(cx, |_, window, _| window.remove_window());
        false
    })?;
    if !shown {
        return Ok(());
    }
    let opened = Instant::now();
    while opened.elapsed() < ICON_LIFE {
        cx.background_executor().timer(FOCUS_CHECK).await;
        if !daemon.read_with(cx, |daemon, _| is_current(daemon))? {
            return Ok(());
        }
        let hyprland = hyprland.clone();
        let active = cx
            .background_spawn(async move { hyprland.active_window() })
            .await;
        if !matches!(active, Ok(Some(window)) if window.address == origin.address) {
            break;
        }
    }
    daemon.update(cx, |daemon, cx| {
        if is_current(daemon) {
            daemon.close_icon(cx);
        }
    })
}

async fn open_popup(
    daemon: &Entity<Daemon>,
    text: String,
    scene: Scene,
    cx: &mut AsyncApp,
) -> Result<()> {
    let weak = daemon.downgrade();
    let (window, view) = cx.update(|cx| {
        let display = display_of(&scene, cx);
        daemon.update(cx, |daemon, cx| daemon.refresh_theme(cx));
        let placement = scene.placement;
        let view = cx.new(|_| Popup::new(weak, text, placement));
        let content = view.clone();
        let window = cx.open_window(popup::options(placement, display), move |_, _| content);
        (window, view)
    });
    let window: AnyWindowHandle = window.await?.into();
    daemon.update(cx, |daemon, cx| {
        let clicks = daemon.close_on_click_outside(window, cx);
        daemon.popup = Some(OpenPopup {
            window,
            view,
            origin: scene.origin,
            _clicks: clicks,
        });
        daemon.follow_theme(cx);
    });
    Ok(())
}

/// Shows the window, and opens it first when needed. `text` replaces what is typed there.
async fn open_main(
    daemon: &Entity<Daemon>,
    tab: Tab,
    text: Option<String>,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let (existing, translator) = daemon.update(cx, |daemon, cx| {
        daemon.close_icon(cx);
        (daemon.main.clone(), daemon.translator.clone())
    });
    let weak = daemon.downgrade();
    // Updating fails when the user has closed the window.
    let shown = existing.filter(|(window, view)| {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |view, cx| view.show(tab, window, cx));
                window.activate_window();
            })
            .is_ok()
    });
    let (window, view) = match shown {
        Some(main) => main,
        None => {
            cx.update(|cx| {
                daemon.update(cx, |daemon, cx| daemon.refresh_theme(cx));
                open_window(window::options(cx), cx, move |window, cx| {
                    cx.new(|cx| MainWindow::new(weak, translator, tab, window, cx))
                })
            })
            .await?
        }
    };
    if let Some(text) = text {
        window.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.set_text(text, window, cx));
        })?;
    }
    daemon.update(cx, |daemon, cx| {
        daemon.main = Some((window, view));
        daemon.follow_theme(cx);
    });
    Ok(json!({ "window": "open" }))
}

impl Daemon {
    pub fn new(translator: Arc<Translator>, hyprland: Hyprland, cx: &mut Context<Self>) -> Self {
        let (palette, _) = theme::load(&paths::theme_dirs());
        style::apply(&palette, cx);
        let mut this = Self {
            translator,
            hyprland,
            popup: None,
            icon: None,
            icon_generation: 0,
            watcher: None,
            main: None,
            generation: 0,
            capturing: false,
            palette,
            theme_task: None,
        };
        this.follow_selection(cx);
        this
    }

    /// Starts or stops watching the selection, as the settings say.
    pub fn follow_selection(&mut self, cx: &mut Context<Self>) {
        let wanted = self.translator.config().icon;
        if wanted == self.watcher.is_some() {
            return;
        }
        if !wanted {
            self.watcher = None;
            self.close_icon(cx);
            return;
        }
        let (sender, changes) = async_channel::unbounded();
        self.watcher = Some(watch::start(move |has_text| {
            let _ = sender.send_blocking(has_text);
        }));
        warm_up(cx).detach();
        // Ends when the watcher is dropped, because the sender goes with it.
        cx.spawn(async move |daemon, cx| {
            while let Ok(has_text) = changes.recv().await {
                let changed = daemon.update(cx, |daemon, cx| {
                    daemon.close_icon(cx);
                    if has_text && daemon.watcher.is_some() {
                        let generation = daemon.icon_generation;
                        cx.spawn(async move |daemon, cx| offer_icon(daemon, generation, cx).await)
                            .detach();
                    }
                });
                if changed.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Also stops an icon that has not opened yet.
    fn close_icon(&mut self, cx: &mut Context<Self>) {
        self.icon_generation += 1;
        if let Some(icon) = self.icon.take() {
            cx.defer(move |cx| {
                let _ = icon
                    .window
                    .update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    /// Opens the popup for the text the icon stands for.
    pub fn open_icon(&mut self, cx: &mut Context<Self>) {
        let Some(OpenIcon {
            window,
            text,
            scene,
        }) = self.icon.take()
        else {
            return;
        };
        self.icon_generation += 1;
        let _ = window.update(cx, |_, window, _| window.remove_window());
        self.close_popup(cx);
        cx.spawn(async move |daemon, cx| {
            let Some(daemon) = daemon.upgrade() else {
                return;
            };
            if open_popup(&daemon, text.clone(), scene, cx).await.is_ok() {
                daemon.update(cx, |daemon, cx| daemon.translate(text, None, cx));
            }
        })
        .detach();
    }

    fn status(&self, cx: &App) -> Value {
        json!({
            "pid": std::process::id(),
            "popup": self.popup.as_ref().map(|popup| popup.view.read(cx).status()),
            "window": self
                .main
                .as_ref()
                .filter(|(window, _)| cx.windows().contains(window))
                .map(|(_, view)| view.read(cx).status(cx)),
            "palette": self.palette,
        })
    }

    fn close_on_click_outside(
        &self,
        popup: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> Option<ClickWatch> {
        let (sender, clicks) = async_channel::unbounded();
        let watch = self
            .hyprland
            .watch_clicks_outside(popup::NAMESPACE, move || {
                let _ = sender.send_blocking(());
            })
            .ok()?;
        // Ends when the popup closes, because the sender goes with its watch.
        cx.spawn(async move |daemon, cx| {
            while clicks.recv().await.is_ok() {
                let _ = daemon.update(cx, |daemon, cx| {
                    let open = daemon.popup.as_ref().map(|open| open.window);
                    if open == Some(popup) {
                        daemon.close_popup(cx);
                    }
                });
            }
        })
        .detach();
        Some(watch)
    }

    pub fn close_popup(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        if let Some(popup) = self.popup.take() {
            // The close button calls this while its own window is being updated.
            cx.defer(move |cx| {
                let _ = popup
                    .window
                    .update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    fn set_phase(&mut self, phase: Phase, note: Option<&'static str>, cx: &mut Context<Self>) {
        if let Some(popup) = &self.popup {
            popup.view.update(cx, |popup, cx| {
                popup.phase = phase;
                popup.note = note;
                cx.notify();
            });
        }
    }

    /// Translates `text` into the open popup. With `replace` the result is pasted over the
    /// selection in that window; the popup stays only when the paste is refused.
    fn translate(
        &mut self,
        text: String,
        replace: Option<Option<ActiveWindow>>,
        cx: &mut Context<Self>,
    ) {
        self.generation += 1;
        let generation = self.generation;
        let translator = self.translator.clone();
        cx.spawn(async move |daemon, cx| {
            let source = text.clone();
            let result: Result<Translation, Exhausted> = cx
                .background_spawn(async move { translator.translate(&source, None) })
                .await;
            let _ = daemon.update(cx, |daemon, cx| {
                if daemon.generation != generation {
                    return;
                }
                match (result, replace) {
                    (Err(error), _) => {
                        daemon.set_phase(Phase::Failed(error.to_string()), None, cx);
                    }
                    (Ok(done), None) => daemon.set_phase(Phase::Done(done), None, cx),
                    (Ok(done), Some(window)) => daemon.paste(text, done, window, cx),
                }
            });
        })
        .detach();
    }

    fn paste(
        &mut self,
        selected: String,
        done: Translation,
        window: Option<ActiveWindow>,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let hyprland = self.hyprland.clone();
        let terminals = self.translator.config().terminals;
        let translated = done.text.clone();
        cx.spawn(async move |daemon, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let Some(window) = window else {
                        return Ok(Err(Refusal::NoWindow));
                    };
                    // A paste into a shell can run commands.
                    if window.is_terminal(&terminals) {
                        return Ok(Err(Refusal::Terminal));
                    }
                    replace::paste_over(&hyprland, &window, &selected, &translated)
                })
                .await;
            let _ = daemon.update(cx, |daemon, cx| {
                if daemon.generation != generation {
                    return;
                }
                match outcome {
                    Ok(Ok(())) => daemon.close_popup(cx),
                    Ok(Err(refusal)) => {
                        daemon.set_phase(Phase::Done(done), Some(refusal.reason()), cx);
                    }
                    Err(_) => {
                        daemon.set_phase(Phase::Done(done), Some("not pasted: clipboard error"), cx)
                    }
                }
            });
        })
        .detach();
    }

    pub fn replace_from_popup(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let origin = popup.origin.clone();
        let view = popup.view.read(cx);
        if let Phase::Done(done) = &view.phase {
            let (selected, done) = (view.source.clone(), done.clone());
            self.paste(selected, done, origin, cx);
        }
    }

    /// Lets the user drag a region, reads the text in it and translates it.
    fn capture(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.capturing, true) {
            return;
        }
        self.close_popup(cx);
        self.close_icon(cx);
        let hyprland = self.hyprland.clone();
        let lang = self.translator.config().ocr_lang;
        cx.spawn(async move |daemon, cx| {
            let picture = cx.background_spawn(async { capture::region() }).await;
            let _ = daemon.update(cx, |daemon, _| daemon.capturing = false);
            // Nothing opens when the user cancelled.
            let (Ok(Some(picture)), Some(daemon)) = (picture, daemon.upgrade()) else {
                return;
            };
            let Ok(scene) = cx
                .background_spawn(async move { read_scene(&hyprland, false) })
                .await
            else {
                return;
            };
            if open_popup(&daemon, String::new(), scene, cx).await.is_err() {
                return;
            }
            let generation = daemon.read_with(cx, |daemon, _| daemon.generation);
            let text = cx
                .background_spawn(async move { ocr::recognize(picture.path(), &lang) })
                .await;
            daemon.update(cx, |daemon, cx| {
                if daemon.generation != generation {
                    return;
                }
                match text {
                    Ok(text) => {
                        if let Some(popup) = &daemon.popup {
                            popup.view.update(cx, |popup, _| {
                                popup.source = text.clone();
                                popup.from_image = true;
                            });
                        }
                        daemon.translate(text, None, cx);
                    }
                    Err(error) => daemon.set_phase(Phase::Failed(error.to_string()), None, cx),
                }
            });
        })
        .detach();
    }

    fn refresh_theme(&mut self, cx: &mut Context<Self>) {
        let (palette, _) = theme::load(&paths::theme_dirs());
        if palette != self.palette {
            style::apply(&palette, cx);
            self.palette = palette;
        }
    }

    /// Moves the text of the popup to the window, where it can be edited.
    pub fn popup_to_window(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let text = popup.view.read(cx).source.clone();
        self.close_popup(cx);
        cx.spawn(async move |daemon, cx| {
            if let Some(daemon) = daemon.upgrade() {
                let _ = open_main(&daemon, Tab::Translate, Some(text), cx).await;
            }
        })
        .detach();
    }

    /// Checks the theme once a second while a window is open. Without a window there is no timer.
    fn follow_theme(&mut self, cx: &mut Context<Self>) {
        self.theme_task = Some(cx.spawn(async move |daemon, cx| {
            loop {
                cx.background_executor().timer(THEME_CHECK).await;
                let open = daemon.update(cx, |daemon, cx| {
                    daemon.refresh_theme(cx);
                    !cx.windows().is_empty()
                });
                if !open.unwrap_or(false) {
                    return;
                }
            }
        }));
    }
}
