//! What happens for each command. Blocking work runs on background threads.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui_kit::*;
use sdich_core::config::{Appearance, Config};
use sdich_core::ipc::{Request, Response};
use sdich_core::lang;
use sdich_core::theme::Palette;
use sdich_core::translator::{Blocked, Replacement, Translator};
#[cfg(target_os = "linux")]
use sdich_core::{ocr, paths, theme};
use sdich_platform::placement::{Placement, Side, beside, place};
use sdich_platform::replace::{self, Refusal};
use sdich_platform::watch::{self, Watcher};
use sdich_platform::{
    ActiveWindow, Change, ClickWatch, Desktop, Monitor, Point as Pointer, Selection, clipboard,
};
use serde_json::{Value, json};

use crate::hotkeys::Keys;
use crate::icon::{self, Icon, Tip};
use crate::popup::{self, Finished, Note, Phase, Popup};
use crate::style;
use crate::surface::Surface;
use crate::text::{self, tr};
use crate::tray::{self, Tray};
use crate::window::{self, MainWindow, Tab};

const THEME_CHECK: Duration = Duration::from_secs(1);
/// How long a selection must stay the same before the icon shows. One drag is many changes.
const ICON_DELAY: Duration = Duration::from_millis(250);
const ICON_LIFE: Duration = Duration::from_secs(4);
/// How often the focus is checked while the icon shows.
const FOCUS_CHECK: Duration = Duration::from_millis(200);
/// How long the popup says that a text was replaced.
const REPLACED_LIFE: Duration = Duration::from_secs(3);
/// Long enough to draw one frame.
const WARM_UP: Duration = Duration::from_millis(200);
/// The class of the main window. Text selected there needs no icon.
const OWN_CLASS: &str = "sdich";

struct OpenPopup {
    window: AnyWindowHandle,
    view: Entity<Popup>,
    /// The window the text was selected in.
    origin: Option<ActiveWindow>,
    /// Closes the popup on a click outside. `None` when the desktop cannot report clicks.
    clicks: Option<ClickWatch>,
}

struct OpenIcon {
    window: AnyWindowHandle,
    view: Entity<Icon>,
    placement: Placement,
    /// The name of the icon under the pointer.
    tip: Option<AnyWindowHandle>,
    /// `None` when the app does not tell it. A click copies it then.
    text: Option<String>,
    scene: Scene,
    /// Closes the icon on a click outside. `None` while it is busy, or when nobody reports clicks.
    clicks: Option<ClickWatch>,
}

pub struct Daemon {
    pub translator: Arc<Translator>,
    desktop: Desktop,
    keys: Keys,
    popup: Option<OpenPopup>,
    icon: Option<OpenIcon>,
    /// Goes up with every change of the selection, so only the last one shows an icon.
    icon_generation: u64,
    /// Runs only while an icon is turned on.
    watcher: Option<Watcher>,
    main: Option<(AnyWindowHandle, Entity<MainWindow>)>,
    /// Goes up when the popup closes or changes, so a late answer is dropped.
    generation: u64,
    #[cfg(target_os = "linux")]
    capturing: bool,
    palette: Palette,
    theme_task: Option<Task<()>>,
    tray: Tray,
}

/// Where the pointer is and what is selected there.
#[derive(Clone)]
struct Scene {
    selection: Selection,
    origin: Option<ActiveWindow>,
    pointer: Pointer,
    monitor: Monitor,
}

/// How far to go for the selected text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    #[cfg(target_os = "linux")]
    None,
    /// Only what the app tells.
    Ask,
    /// Copies the text when the app does not tell it. Only for a person who asked for the text,
    /// because the app gets Ctrl+C.
    Copy,
}

fn read_scene(desktop: &Desktop, reading: Reading, terminals: &[String]) -> Result<Scene> {
    let (pointer, monitor) = desktop.pointer()?;
    let origin = desktop.active_window()?;
    // Ctrl+C stops the program in a terminal.
    let may_copy = reading == Reading::Copy
        && origin
            .as_ref()
            .is_some_and(|window| !window.is_terminal(terminals));
    let selection = match reading {
        #[cfg(target_os = "linux")]
        Reading::None => Selection::Nothing,
        Reading::Ask | Reading::Copy => desktop.selection(may_copy)?,
    };
    // The text belongs to this window only when the focus did not move while it was read.
    let origin = origin.filter(|before| {
        desktop
            .active_window()
            .is_ok_and(|now| now.is_some_and(|now| now.address == before.address))
    });
    Ok(Scene {
        selection,
        origin,
        pointer,
        monitor,
    })
}

/// Copies without GPUI: the popup has no keyboard focus, so Wayland would refuse its copy.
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
        Request::Smart { on } => switch_smart(daemon, on, cx).await,
        #[cfg(target_os = "linux")]
        Request::Ocr => {
            daemon.update(cx, |daemon, cx| daemon.capture(cx));
            Ok(Value::Null)
        }
        #[cfg(not(target_os = "linux"))]
        Request::Ocr => Err(anyhow::anyhow!("sdich cannot read the screen here yet")),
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
            daemon.update(cx, |daemon, cx| daemon.follow_config(cx));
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

async fn switch_smart(
    daemon: &Entity<Daemon>,
    on: Option<bool>,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let translator = daemon.read_with(cx, |daemon, _| daemon.translator.clone());
    let on = cx
        .background_spawn(async move {
            let on = on.unwrap_or(!translator.config().smart.on);
            translator.update(|config| config.smart.on = on)?;
            anyhow::Ok(on)
        })
        .await?;
    daemon.update(cx, |daemon, cx| {
        daemon.notify(if on {
            tr("Smart editing is on", "Đã bật chỉnh sửa thông minh")
        } else {
            tr("Smart editing is off", "Đã tắt chỉnh sửa thông minh")
        });
        daemon.follow_config(cx);
        daemon.update_main(cx, move |main, _, cx| main.show_smart(on, cx));
    });
    Ok(json!({ "smart": on }))
}

async fn show_selection(
    daemon: &Entity<Daemon>,
    replace: bool,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let (desktop, terminals) = daemon.update(cx, |daemon, cx| {
        daemon.close_icon(cx);
        daemon.tools()
    });
    let scene = cx
        .background_spawn(async move { read_scene(&desktop, Reading::Copy, &terminals) })
        .await?;
    let text = scene.selection.clone().text().unwrap_or_default();
    let (pinned, same) = daemon.read_with(cx, |daemon, cx| {
        daemon.popup.as_ref().map_or((false, false), |popup| {
            let view = popup.view.read(cx);
            (view.pinned, text.is_empty() || view.source == text)
        })
    });
    if pinned && text.is_empty() {
        return Ok(json!({ "popup": "open" }));
    }
    if same && !pinned && !replace {
        daemon.update(cx, |daemon, cx| daemon.close_popup(cx));
        return Ok(json!({ "popup": "closed" }));
    }
    let origin = scene.origin.clone();
    open_popup(daemon, text.clone(), scene, cx).await?;
    daemon.update(cx, |daemon, cx| {
        if text.is_empty() {
            let reason = tr("Select some text first.", "Bôi đen một đoạn chữ trước đã.");
            daemon.finish(Finished::failed(reason.into()), cx);
        } else if replace {
            daemon.replace(text, origin, cx);
        } else {
            daemon.read(text, None, cx);
        }
    });
    Ok(json!({ "popup": "open" }))
}

/// Translates `text` and pastes it over the selection in the window `origin`. `None` when nobody
/// waits for it any more; nothing is pasted then.
async fn replace_text(
    daemon: &WeakEntity<Daemon>,
    text: String,
    origin: Option<ActiveWindow>,
    is_wanted: impl Fn(&Daemon) -> bool,
    cx: &mut AsyncApp,
) -> Option<Finished> {
    let translator = daemon
        .read_with(cx, |daemon, _| daemon.translator.clone())
        .ok()?;
    let source = text.clone();
    let (smart, result) = cx
        .background_spawn(async move {
            let smart = translator.config().smart.on;
            (smart, translator.replacement(&source))
        })
        .await;
    if !daemon.read_with(cx, |daemon, _| is_wanted(daemon)).ok()? {
        return None;
    }
    let Replacement {
        translation,
        blocked,
    } = match result {
        Ok(replacement) => replacement,
        Err(error) => return Some(Finished::failed(text::exhausted(&error))),
    };
    let edited = smart && !matches!(blocked, Some(Blocked::NotEdited(_)));
    let note = match blocked {
        Some(blocked) => Note::Kept(text::blocked(&blocked)),
        None => paste(daemon, text, translation.text.clone(), origin, cx).await,
    };
    let is_wanted = daemon.read_with(cx, |daemon, _| is_wanted(daemon)).ok()?;
    is_wanted.then_some(Finished {
        phase: Phase::Done(translation),
        note: Some(note),
        edited,
    })
}

async fn paste(
    daemon: &WeakEntity<Daemon>,
    selected: String,
    translated: String,
    origin: Option<ActiveWindow>,
    cx: &mut AsyncApp,
) -> Note {
    let tools = daemon.read_with(cx, |daemon, _| daemon.tools());
    let outcome = match tools {
        Err(error) => Err(error),
        Ok((desktop, terminals)) => {
            cx.background_spawn(async move {
                let Some(window) = origin else {
                    return Ok(Err(Refusal::NoWindow));
                };
                // A paste into a shell can run commands.
                if window.is_terminal(&terminals) {
                    return Ok(Err(Refusal::Terminal));
                }
                replace::paste_over(&desktop, &window, &selected, &translated)
            })
            .await
        }
    };
    match outcome {
        Ok(Ok(())) => Note::Replaced,
        Ok(Err(refusal)) => Note::Kept(text::refusal(refusal).into()),
        Err(_) => Note::Kept(
            tr(
                "Not pasted: the clipboard did not answer.",
                "Chưa dán: clipboard không trả lời.",
            )
            .into(),
        ),
    }
}

/// The first window prepares the GPU, which takes longer than all other work of the first icon. An
/// empty pixel does that before it is needed.
fn warm_up(desktop: Desktop, cx: &mut App) -> Task<Result<()>> {
    cx.spawn(async move |cx| {
        let (_, monitor) = cx
            .background_spawn(async move { desktop.pointer() })
            .await?;
        let surface = Surface {
            name: "sdich-warm-up",
            placement: Placement {
                left: 0.0,
                side: Side::Below,
                margin: 0.0,
                max_height: 1.0,
            },
            monitor,
        };
        let pixel = size(px(1.0), px(1.0));
        let window = cx
            .update(|cx| surface.open(pixel, cx, |_, cx| cx.new(|_| EmptyView)))
            .await?;
        cx.background_executor().timer(WARM_UP).await;
        window.update(cx, |_, window, _| window.remove_window())
    })
}

/// Shows the icons when the selection stays the same for a moment, and takes them away again.
async fn offer_icon(
    daemon: WeakEntity<Daemon>,
    generation: u64,
    over_text: bool,
    cx: &mut AsyncApp,
) -> Result<()> {
    cx.background_executor().timer(ICON_DELAY).await;
    let is_current = |daemon: &Daemon| daemon.icon_generation == generation;
    let (current, desktop, keys, config) = daemon.read_with(cx, |daemon, _| {
        let config = daemon.translator.config();
        (
            is_current(daemon),
            daemon.desktop.clone(),
            daemon.keys.clone(),
            config,
        )
    })?;
    if !current {
        return Ok(());
    }
    let (reader, terminals) = (desktop.clone(), config.terminals.clone());
    let (scene, hotkeys) = cx
        .background_spawn(async move {
            let hotkeys = keys.read().unwrap_or_default();
            read_scene(&reader, Reading::Ask, &terminals).map(|scene| (scene, hotkeys))
        })
        .await?;
    let Some(origin) = scene.origin.clone() else {
        return Ok(());
    };
    let text = scene.selection.clone().text();
    let offers = match &text {
        Some(text) => lang::is_translatable(text),
        None => {
            // A terminal cannot be asked to copy, so an icon there would do nothing.
            over_text
                && scene.selection == Selection::Nothing
                && !origin.is_terminal(&config.terminals)
        }
    };
    let hidden = config.icon_never_in.iter().map(String::as_str);
    // A paste into a shell can run commands.
    let replace = config.replace_icon && !origin.is_terminal(&config.terminals);
    if !(config.icon || replace)
        || !offers
        || hidden
            .chain([OWN_CLASS])
            .any(|class| class.eq_ignore_ascii_case(&origin.class))
        || !daemon.read_with(cx, |daemon, _| is_current(daemon))?
    {
        return Ok(());
    }
    let icon = Icon::new(daemon.clone(), &config, replace, hotkeys);
    let width = icon::width(config.icon_size, config.icon && replace);
    let height = config.icon_size;
    let placement = place(scene.pointer, &scene.monitor, width, height as f32);
    let (window, view) = cx.update(|cx| {
        let surface = Surface {
            name: icon::NAMESPACE,
            placement,
            monitor: scene.monitor.clone(),
        };
        let view = cx.new(|_| icon);
        let content = view.clone();
        let size = size(px(width), px(height as f32));
        (surface.open(size, cx, move |_, _| content), view)
    });
    let window: AnyWindowHandle = window.await?.into();
    let shown = daemon.update(cx, |daemon, cx| {
        if is_current(daemon) {
            // The app may keep its selection after a click, so a change of that is not enough. On
            // Windows the watcher of the selection reports every click already.
            let clicks = if cfg!(windows) {
                None
            } else {
                daemon.close_on_click_outside(icon::NAMESPACE, window, cx)
            };
            daemon.icon = Some(OpenIcon {
                window,
                view,
                placement,
                tip: None,
                text,
                scene,
                clicks,
            });
            return true;
        }
        let _ = window.update(cx, |_, window, _| window.remove_window());
        false
    })?;
    if !shown {
        return Ok(());
    }
    let mut left_alone = Instant::now();
    while left_alone.elapsed() < ICON_LIFE {
        cx.background_executor().timer(FOCUS_CHECK).await;
        let state = daemon.update(cx, |daemon, cx| {
            let icon = daemon.icon.as_ref().filter(|_| is_current(daemon))?;
            let view = icon.view.read(cx);
            Some((view.busy, is_hovered(icon.window, cx)))
        })?;
        // A busy icon stays until its text is replaced.
        let Some((false, hovered)) = state else {
            return Ok(());
        };
        if hovered {
            left_alone = Instant::now();
        }
        let desktop = desktop.clone();
        let active = cx
            .background_spawn(async move { desktop.active_window() })
            .await;
        if !matches!(active, Ok(Some(window)) if window.address == origin.address) {
            break;
        }
    }
    daemon.update(cx, |daemon, cx| {
        if is_current(daemon) && !daemon.icon_is_busy(cx) {
            daemon.close_icon(cx);
        }
    })
}

/// Shows an empty popup for `text`. A pinned one stays where it is and takes the text.
async fn open_popup(
    daemon: &Entity<Daemon>,
    text: String,
    scene: Scene,
    cx: &mut AsyncApp,
) -> Result<()> {
    let weak = daemon.downgrade();
    let opened = cx.update(|cx| {
        daemon.update(cx, |daemon, cx| {
            daemon.refresh_theme(cx);
            daemon.generation += 1;
            let terminals = daemon.translator.config().terminals;
            let choices = daemon.translator.choices();
            let editable = scene
                .origin
                .as_ref()
                .is_some_and(|window| !window.is_terminal(&terminals));
            if let Some(popup) = daemon
                .popup
                .as_mut()
                .filter(|popup| popup.view.read(cx).pinned)
            {
                popup.origin.clone_from(&scene.origin);
                popup.view.update(cx, |view, cx| {
                    view.take_text(text, editable, choices);
                    cx.notify();
                });
                return None;
            }
            daemon.close_popup(cx);
            let placement = place(
                scene.pointer,
                &scene.monitor,
                popup::WIDTH,
                popup::MAX_HEIGHT,
            );
            let surface = Surface {
                name: popup::NAMESPACE,
                placement,
                monitor: scene.monitor.clone(),
            };
            let shown = surface.clone();
            let view = cx.new(|_| {
                let mut popup = Popup::new(weak, shown);
                popup.take_text(text, editable, choices);
                popup
            });
            let content = view.clone();
            let window = surface.open(popup::first_size(&surface), cx, move |_, _| content);
            Some((window, view))
        })
    });
    let Some((window, view)) = opened else {
        return Ok(());
    };
    let window: AnyWindowHandle = window.await?.into();
    daemon.update(cx, |daemon, cx| {
        let clicks = daemon.close_on_click_outside(popup::NAMESPACE, window, cx);
        daemon.popup = Some(OpenPopup {
            window,
            view,
            origin: scene.origin,
            clicks,
        });
        daemon.follow_theme(cx);
    });
    Ok(())
}

/// Shows the window, and opens it first when needed. `text` replaces what is typed there, and is
/// translated into the language beside it, or into the automatic one.
async fn open_main(
    daemon: &Entity<Daemon>,
    tab: Tab,
    text: Option<(String, Option<String>)>,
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
                let keys = daemon.read(cx).keys.clone();
                daemon.update(cx, |daemon, cx| daemon.refresh_theme(cx));
                open_window(window::options(cx), cx, move |window, cx| {
                    // Windows leaves a new window of a background program behind the others.
                    #[cfg(windows)]
                    window.activate_window();
                    cx.new(|cx| MainWindow::new(weak, translator, keys, tab, window, cx))
                })
            })
            .await?
        }
    };
    if let Some((text, to)) = text {
        window.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.set_text(text, to, window, cx));
        })?;
    }
    daemon.update(cx, |daemon, cx| {
        daemon.main = Some((window, view));
        daemon.follow_theme(cx);
    });
    Ok(json!({ "window": "open" }))
}

/// Does what is asked for in the tray or with a hotkey.
fn follow_requests(cx: &mut Context<Daemon>) -> async_channel::Sender<Request> {
    let (sender, asked) = async_channel::unbounded();
    cx.spawn(async move |daemon, cx| {
        while let Ok(request) = asked.recv().await {
            let Some(daemon) = daemon.upgrade() else {
                return;
            };
            if request == Request::Quit {
                daemon.read_with(cx, |daemon, _| {
                    daemon.notify(if daemon.keys.start_sdich() {
                        tr(
                            "sdich stopped. A hotkey starts it again.",
                            "sdich đã tắt. Bấm phím tắt là chạy lại.",
                        )
                    } else {
                        tr("sdich stopped.", "sdich đã tắt.")
                    });
                });
            }
            let answer = handle(&daemon, request, cx).await;
            // Nobody else sees why a key or the tray did nothing.
            if let (false, Some(reason)) = (answer.ok, answer.data.as_str()) {
                daemon.read_with(cx, |daemon, _| daemon.notify(reason));
            }
        }
    })
    .detach();
    sender
}

/// Whether the pointer is over a window.
fn is_hovered(window: AnyWindowHandle, cx: &mut App) -> bool {
    window
        .update(cx, |_, window, _| window.is_window_hovered())
        .unwrap_or(false)
}

fn palette(config: &Config, desktop: &Desktop, cx: &App) -> Palette {
    match config.appearance {
        Appearance::Omarchy => system_palette(desktop, cx),
        Appearance::Light => Palette::light(),
        Appearance::Dark => Palette::default(),
    }
}

#[cfg(target_os = "linux")]
fn system_palette(desktop: &Desktop, cx: &App) -> Palette {
    match desktop {
        Desktop::Hyprland(_) => theme::load(&paths::theme_dirs()).0,
        Desktop::Plasma(_) => light_or_dark(cx),
    }
}

#[cfg(windows)]
fn system_palette(_: &Desktop, cx: &App) -> Palette {
    light_or_dark(cx)
}

fn light_or_dark(cx: &App) -> Palette {
    match cx.window_appearance() {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Palette::light(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Palette::default(),
    }
}

/// Closes a window after this event, because a click in it may still use it.
fn close_window(window: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    });
}

impl Daemon {
    pub fn new(translator: Arc<Translator>, desktop: Desktop, cx: &mut Context<Self>) -> Self {
        let palette = palette(&translator.config(), &desktop, cx);
        style::apply(&palette, cx);
        let requests = follow_requests(cx);
        let keys = Keys::new(desktop.clone(), translator.clone(), requests.clone());
        let mut this = Self {
            translator,
            desktop,
            keys: keys.clone(),
            popup: None,
            icon: None,
            icon_generation: 0,
            watcher: None,
            main: None,
            generation: 0,
            #[cfg(target_os = "linux")]
            capturing: false,
            palette,
            theme_task: None,
            tray: Tray::start(requests),
        };
        this.follow_config(cx);
        // KWin closes the popup and the icon itself on a click outside.
        let daemon = cx.weak_entity();
        cx.on_window_closed(move |cx, closed| {
            let daemon = daemon.clone();
            // Later, because the daemon can be the one that closes a window right now.
            cx.defer(move |cx| {
                let _ = daemon.update(cx, |daemon, cx| {
                    let open = daemon.popup.as_ref();
                    if open.is_some_and(|popup| popup.window.window_id() == closed) {
                        daemon.close_popup(cx);
                    }
                    let open = daemon.icon.as_ref();
                    // A busy one still replaces its text.
                    if open.is_some_and(|icon| icon.window.window_id() == closed)
                        && !daemon.icon_is_busy(cx)
                    {
                        daemon.close_icon(cx);
                    }
                });
            });
        })
        .detach();
        cx.spawn(async move |daemon, cx| {
            if let Err(taken) = cx.background_spawn(async move { keys.register() }).await {
                let _ = daemon.read_with(cx, |daemon, _| daemon.notify(&taken));
            }
        })
        .detach();
        this
    }

    /// Makes the settings take effect, at the start and after each change.
    pub fn follow_config(&mut self, cx: &mut Context<Self>) {
        let config = self.translator.config();
        cx.set_reduce_motion(!config.motion);
        if text::use_language(config.ui()) {
            self.update_main(cx, |main, window, cx| main.relabel(window, cx));
            cx.refresh_windows();
        }
        self.tray.show(config.smart.on);
        self.refresh_theme(cx);
        self.follow_selection(config.icon || config.replace_icon, cx);
    }

    /// Runs after this event, because a view of the window may have caused it.
    fn update_main(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut MainWindow, &mut Window, &mut Context<MainWindow>) + 'static,
    ) {
        let Some((window, view)) = self.main.clone() else {
            return;
        };
        cx.defer(move |cx| {
            // Fails when the user has closed the window.
            let _ = window.update(cx, |_, window, cx| {
                view.update(cx, |view, cx| change(view, window, cx));
            });
        });
    }

    fn notify(&self, message: &str) {
        if self.translator.config().notifications {
            tray::notify(message);
        }
    }

    /// What reading and pasting need: the desktop, and the terminals to keep out of.
    fn tools(&self) -> (Desktop, Vec<String>) {
        (self.desktop.clone(), self.translator.config().terminals)
    }

    /// Starts or stops watching the selection.
    fn follow_selection(&mut self, wanted: bool, cx: &mut Context<Self>) {
        if wanted == self.watcher.is_some() {
            return;
        }
        if !wanted {
            self.watcher = None;
            self.close_icon(cx);
            return;
        }
        let (sender, changes) = async_channel::unbounded();
        self.watcher = Some(watch::start(move |change| {
            let _ = sender.send_blocking(change);
        }));
        warm_up(self.desktop.clone(), cx).detach();
        // Ends when the watcher is dropped, because the sender goes with it.
        cx.spawn(async move |daemon, cx| {
            while let Ok(change) = changes.recv().await {
                let changed = daemon.update(cx, |daemon, cx| {
                    // The paste itself changes the selection.
                    if daemon.icon_is_busy(cx) {
                        return;
                    }
                    daemon.close_icon(cx);
                    if let Change::Selected { over_text } = change
                        && daemon.watcher.is_some()
                    {
                        let generation = daemon.icon_generation;
                        cx.spawn(async move |daemon, cx| {
                            offer_icon(daemon, generation, over_text, cx).await
                        })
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

    fn icon_is_busy(&self, cx: &App) -> bool {
        self.icon
            .as_ref()
            .is_some_and(|icon| icon.view.read(cx).busy)
    }

    /// Also stops an icon that has not opened yet, and a replacement that is not pasted yet.
    fn close_icon(&mut self, cx: &mut Context<Self>) {
        self.icon_generation += 1;
        self.hide_tip(cx);
        if let Some(icon) = self.icon.take() {
            close_window(icon.window, cx);
        }
    }

    /// Shows the name of an icon beside it. `offset` is where that icon starts in the surface.
    pub fn show_tip(
        &mut self,
        label: SharedString,
        width: f32,
        offset: f32,
        cx: &mut Context<Self>,
    ) {
        self.hide_tip(cx);
        let generation = self.icon_generation;
        let Some(icon) = &self.icon else { return };
        let monitor = &icon.scene.monitor;
        let height = self.translator.config().icon_size as f32;
        let mut under = icon.placement;
        under.left += offset;
        let placement = beside(&under, height, monitor, width, icon::TIP_HEIGHT);
        let surface = Surface {
            name: "sdich-tip",
            placement,
            monitor: monitor.clone(),
        };
        cx.spawn(async move |daemon, cx| {
            let tip = cx.update(|cx| {
                let size = size(px(width), px(icon::TIP_HEIGHT));
                surface.open(size, cx, |_, cx| cx.new(|_| Tip(label)))
            });
            let Ok(tip) = tip.await else { return };
            let tip: AnyWindowHandle = tip.into();
            let _ = daemon.update(cx, |daemon, cx| {
                let shown = daemon.icon_generation == generation;
                match daemon.icon.as_mut().filter(|_| shown) {
                    // The pointer may have left while the surface opened.
                    Some(icon) if icon.tip.is_none() && is_hovered(icon.window, cx) => {
                        icon.tip = Some(tip);
                    }
                    _ => close_window(tip, cx),
                }
            });
        })
        .detach();
    }

    pub fn hide_tip(&mut self, cx: &mut Context<Self>) {
        if let Some(tip) = self.icon.as_mut().and_then(|icon| icon.tip.take()) {
            close_window(tip, cx);
        }
    }

    /// Opens the popup for the text the icon stands for.
    pub fn open_icon(&mut self, cx: &mut Context<Self>) {
        let Some((text, scene)) = self
            .icon
            .as_ref()
            .map(|icon| (icon.text.clone(), icon.scene.clone()))
        else {
            return;
        };
        self.close_icon(cx);
        cx.spawn(async move |daemon, cx| {
            let Some(daemon) = daemon.upgrade() else {
                return;
            };
            let Some(text) = text else {
                // The hotkey does the same: copy the text, or say that there is none.
                let _ = show_selection(&daemon, false, cx).await;
                return;
            };
            if open_popup(&daemon, text.clone(), scene, cx).await.is_ok() {
                daemon.update(cx, |daemon, cx| daemon.read(text, None, cx));
            }
        })
        .detach();
    }

    /// Replaces the text the icon stands for. The icon stays until that is done, and the popup
    /// then says how it went.
    pub fn replace_from_icon(&mut self, cx: &mut Context<Self>) {
        self.hide_tip(cx);
        let Some(icon) = &mut self.icon else { return };
        icon.clicks = None;
        icon.view.update(cx, |icon, cx| {
            icon.start_work();
            cx.notify();
        });
        let generation = self.icon_generation;
        let (text, scene) = (icon.text.clone(), icon.scene.clone());
        cx.spawn(async move |daemon, cx| {
            let is_wanted = |daemon: &Daemon| daemon.icon_generation == generation;
            let Some(text) = text else {
                if let Some(daemon) = daemon.upgrade() {
                    let _ = show_selection(&daemon, true, cx).await;
                }
                return;
            };
            let origin = scene.origin.clone();
            let done = replace_text(&daemon, text.clone(), origin, is_wanted, cx).await;
            let (Some(done), Some(daemon)) = (done, daemon.upgrade()) else {
                return;
            };
            daemon.update(cx, |daemon, cx| daemon.close_icon(cx));
            if open_popup(&daemon, text, scene, cx).await.is_ok() {
                daemon.update(cx, |daemon, cx| daemon.finish(done, cx));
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
        namespace: &'static str,
        window: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> Option<ClickWatch> {
        let (sender, clicks) = async_channel::unbounded();
        let watch = self
            .desktop
            .watch_clicks_outside(namespace, move || {
                let _ = sender.send_blocking(());
            })
            .ok()?;
        // Ends when the window closes, because the sender goes with its watch.
        cx.spawn(async move |daemon, cx| {
            while clicks.recv().await.is_ok() {
                let _ = daemon.update(cx, |daemon, cx| {
                    let open = daemon.popup.as_ref();
                    if open.is_some_and(|open| open.window == window && !open.view.read(cx).pinned)
                    {
                        daemon.close_popup(cx);
                    }
                    let open = daemon.icon.as_ref();
                    if open.is_some_and(|open| open.window == window && !open.view.read(cx).busy) {
                        daemon.close_icon(cx);
                    }
                });
            }
        })
        .detach();
        Some(watch)
    }

    /// A pinned popup stays open whatever is clicked, so nobody has to watch the clicks.
    pub fn follow_pin(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let clicks = if popup.view.read(cx).pinned {
            None
        } else {
            self.close_on_click_outside(popup::NAMESPACE, popup.window, cx)
        };
        if let Some(popup) = &mut self.popup {
            popup.clicks = clicks;
        }
    }

    pub fn close_popup(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        if let Some(popup) = self.popup.take() {
            close_window(popup.window, cx);
        }
    }

    fn update_popup(&mut self, change: impl FnOnce(&mut Popup), cx: &mut Context<Self>) {
        if let Some(popup) = &self.popup {
            popup.view.update(cx, |popup, cx| {
                change(popup);
                cx.notify();
            });
        }
    }

    /// Shows a result. A popup that only says "Replaced" goes away on its own.
    fn finish(&mut self, done: Finished, cx: &mut Context<Self>) {
        let replaced = done.note == Some(Note::Replaced);
        self.update_popup(|popup| popup.finish(done), cx);
        if !replaced {
            return;
        }
        let generation = self.generation;
        cx.spawn(async move |daemon, cx| {
            loop {
                cx.background_executor().timer(REPLACED_LIFE).await;
                let waits = daemon.update(cx, |daemon, cx| {
                    let popup = daemon
                        .popup
                        .as_ref()
                        .filter(|_| daemon.generation == generation)
                        .filter(|popup| !popup.view.read(cx).pinned);
                    let Some(window) = popup.map(|popup| popup.window) else {
                        return false;
                    };
                    // The pointer may be on its way to a button.
                    let waits = is_hovered(window, cx);
                    if !waits {
                        daemon.close_popup(cx);
                    }
                    waits
                });
                if !waits.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Translates `text` into the open popup, into `to` or into the automatic language.
    fn read(&mut self, text: String, to: Option<String>, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        let translator = self.translator.clone();
        let target = to.clone().unwrap_or_else(|| translator.direction(&text));
        let only = self.popup.as_ref();
        let only = only.and_then(|popup| popup.view.read(cx).only);
        self.update_popup(|popup| popup.start(target, to.clone()), cx);
        cx.spawn(async move |daemon, cx| {
            let result = cx
                .background_spawn(
                    async move { translator.translate_by(only, &text, to.as_deref()) },
                )
                .await;
            let done = match result {
                Ok(translation) => Finished {
                    phase: Phase::Done(translation),
                    note: None,
                    edited: false,
                },
                Err(error) => Finished::failed(text::exhausted(&error)),
            };
            let _ = daemon.update(cx, |daemon, cx| {
                if daemon.generation == generation {
                    daemon.finish(done, cx);
                }
            });
        })
        .detach();
    }

    /// Translates `text` and pastes it over the selection in `origin`. The popup says how it went.
    fn replace(&mut self, text: String, origin: Option<ActiveWindow>, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        let target = self.translator.config().replace_into;
        let target = target.unwrap_or_else(|| self.translator.direction(&text));
        self.update_popup(|popup| popup.start(target, None), cx);
        cx.spawn(async move |daemon, cx| {
            let is_wanted = |daemon: &Daemon| daemon.generation == generation;
            if let Some(done) = replace_text(&daemon, text, origin, is_wanted, cx).await {
                let _ = daemon.update(cx, |daemon, cx| daemon.finish(done, cx));
            }
        })
        .detach();
    }

    /// Pastes the translation that the popup shows.
    pub fn replace_from_popup(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let origin = popup.origin.clone();
        let view = popup.view.read(cx);
        let Phase::Done(done) = &view.phase else {
            return;
        };
        let (selected, done, edited) = (view.source.clone(), done.clone(), view.edited);
        let generation = self.generation;
        cx.spawn(async move |daemon, cx| {
            let note = paste(&daemon, selected, done.text.clone(), origin, cx).await;
            let _ = daemon.update(cx, |daemon, cx| {
                if daemon.generation == generation {
                    let done = Finished {
                        phase: Phase::Done(done),
                        note: Some(note),
                        edited,
                    };
                    daemon.finish(done, cx);
                }
            });
        })
        .detach();
    }

    /// Translates the text of the popup into another language and remembers that one.
    pub fn pick_language(&mut self, code: &'static str, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let text = popup.view.read(cx).source.clone();
        self.read(text, Some(code.into()), cx);
        let translator = self.translator.clone();
        cx.background_spawn(async move {
            // The list is only a convenience, so a failure is not worth a message.
            let _ = translator.update(|config| config.remember_language(code));
        })
        .detach();
    }

    /// Translates the text of the popup again with one provider. Their order in the settings stays.
    pub fn pick_provider(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let view = popup.view.read(cx);
        let (text, to) = (view.source.clone(), view.picked.clone());
        popup.view.update(cx, |popup, _| popup.only = Some(id));
        self.read(text, to, cx);
    }

    /// Asks every provider again, also those that did not answer a moment ago.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let view = popup.view.read(cx);
        let (text, to) = (view.source.clone(), view.picked.clone());
        self.translator.wake();
        self.read(text, to, cx);
    }

    /// Lets the user drag a region, reads the text in it and translates it.
    #[cfg(target_os = "linux")]
    fn capture(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.capturing, true) {
            return;
        }
        let pinned = |popup: &OpenPopup| popup.view.read(cx).pinned;
        if !self.popup.as_ref().is_some_and(pinned) {
            self.close_popup(cx);
        }
        self.close_icon(cx);
        let desktop = self.desktop.clone();
        let screen = desktop.clone();
        let lang = self.translator.config().ocr_lang;
        cx.spawn(async move |daemon, cx| {
            let picture = cx.background_spawn(async move { screen.region() }).await;
            let _ = daemon.update(cx, |daemon, _| daemon.capturing = false);
            // Nothing opens when the user cancelled.
            let (Ok(Some(picture)), Some(daemon)) = (picture, daemon.upgrade()) else {
                return;
            };
            let Ok(scene) = cx
                .background_spawn(async move { read_scene(&desktop, Reading::None, &[]) })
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
                        daemon.update_popup(
                            |popup| {
                                popup.source.clone_from(&text);
                                popup.from_image = true;
                            },
                            cx,
                        );
                        daemon.read(text, None, cx);
                    }
                    Err(error) => daemon.finish(Finished::failed(text::ocr(&error)), cx),
                }
            });
        })
        .detach();
    }

    fn refresh_theme(&mut self, cx: &mut Context<Self>) {
        let palette = palette(&self.translator.config(), &self.desktop, cx);
        if palette != self.palette {
            style::apply(&palette, cx);
            self.palette = palette;
        }
    }

    /// Moves the text of the popup to the window, where it can be edited.
    pub fn popup_to_window(&mut self, cx: &mut Context<Self>) {
        let Some(popup) = &self.popup else { return };
        let view = popup.view.read(cx);
        let text = (view.source.clone(), view.picked.clone());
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
