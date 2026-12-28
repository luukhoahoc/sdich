//! The background process of sdich. It owns the windows and answers the command line.

// Without this, Windows opens a console beside sdich.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod choice;
mod daemon;
mod hotkeys;
mod hotkeys_view;
mod icon;
#[cfg(target_os = "macos")]
mod permission;
mod popup;
mod providers;
mod server;
mod settings;
mod style;
mod surface;
mod text;
mod tray;
mod window;

/// The start at login and the command line pass it. Without it a person started sdich, and wants to
/// see something.
#[cfg(any(windows, target_os = "macos"))]
const BACKGROUND: &str = "--background";

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    if !run(false)? {
        eprintln!("sdich is already running");
    }
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn main() {
    use sdich_core::{ipc, paths};

    let show = !std::env::args().any(|argument| argument == BACKGROUND);
    // Without the permission nothing works, so the window that says so opens in any case.
    #[cfg(target_os = "macos")]
    let show = show || !sdich_platform::macos::is_allowed();
    let done = run(show).and_then(|started| {
        if !started && show {
            ipc::send(&paths::socket(), &ipc::Request::Input)?;
        }
        Ok(())
    });
    if let Err(error) = done {
        // There is no console to print to.
        #[cfg(windows)]
        let _ = sdich_platform::windows::session::notify(&format!("{error:#}"));
        #[cfg(target_os = "macos")]
        {
            eprintln!("{error:#}");
            let _ = sdich_platform::macos::session::notify(&format!("{error:#}"));
        }
        std::process::exit(1);
    }
}

/// Runs until sdich quits. False when it runs already. `show` opens the window at the start.
fn run(show: bool) -> anyhow::Result<bool> {
    use std::sync::Arc;

    use gpui_kit::{AppContext as _, QuitMode};
    use sdich_core::{ipc::Request, keystore, log::Log, paths, translator::Translator};

    let Some(server) = server::Server::bind(&paths::socket())? else {
        return Ok(false);
    };
    let translator = Translator::open(
        paths::config_dir(),
        Log::new(paths::state_dir()),
        keystore::open(),
    )?;
    let desktop = sdich_platform::Desktop::discover()?;
    let (sender, receiver) = async_channel::unbounded();

    let application = gpui_kit::application()
        .with_assets(style::Icons)
        // The process waits for hotkeys without any window.
        .with_quit_mode(QuitMode::Explicit);
    // sdich lives in the menu bar, without an icon in the Dock.
    #[cfg(target_os = "macos")]
    let application = application.with_windowing(gpui_kit::WindowingRequest::Headless);
    // Opening the app again while it runs shows its window.
    #[cfg(target_os = "macos")]
    {
        let sender = sender.clone();
        application.on_reopen(move |_| {
            let (reply, _) = std::sync::mpsc::channel();
            let _ = sender.try_send((Request::Input, reply));
        });
    }
    application.run(move |cx| {
        gpui_kit::init(cx);
        let daemon = cx.new(|cx| daemon::Daemon::new(Arc::new(translator), desktop, cx));
        server.listen(sender);
        cx.spawn(async move |cx| {
            if show {
                daemon::handle(&daemon, Request::Input, cx).await;
            }
            while let Ok((request, reply)) = receiver.recv().await {
                // Reading the keyring can take long, and a hotkey must not wait for it.
                if request == Request::Reload {
                    let daemon = daemon.clone();
                    cx.spawn(async move |cx| {
                        let _ = reply.send(daemon::handle(&daemon, request, cx).await);
                    })
                    .detach();
                    continue;
                }
                let response = daemon::handle(&daemon, request, cx).await;
                let _ = reply.send(response);
            }
        })
        .detach();
    });
    Ok(true)
}
