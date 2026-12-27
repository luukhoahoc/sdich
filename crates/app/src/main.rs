//! The background process of sdich. It owns the windows and answers the command line.

// Without this, Windows opens a console beside sdich.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(target_os = "macos"))]
mod choice;
#[cfg(not(target_os = "macos"))]
mod daemon;
#[cfg(not(target_os = "macos"))]
mod hotkeys;
#[cfg(not(target_os = "macos"))]
mod hotkeys_view;
#[cfg(not(target_os = "macos"))]
mod icon;
#[cfg(not(target_os = "macos"))]
mod popup;
#[cfg(not(target_os = "macos"))]
mod providers;
#[cfg(not(target_os = "macos"))]
mod server;
#[cfg(not(target_os = "macos"))]
mod settings;
#[cfg(not(target_os = "macos"))]
mod style;
#[cfg(not(target_os = "macos"))]
mod surface;
#[cfg(not(target_os = "macos"))]
mod text;
#[cfg(not(target_os = "macos"))]
mod tray;
#[cfg(not(target_os = "macos"))]
mod window;

/// The start with Windows and the command line pass it. Without it a person started sdich, and wants
/// to see something.
#[cfg(windows)]
const BACKGROUND: &str = "--background";

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    if !run(false)? {
        eprintln!("sdich is already running");
    }
    Ok(())
}

#[cfg(windows)]
fn main() {
    use sdich_core::{ipc, paths};

    let show = !std::env::args().any(|argument| argument == BACKGROUND);
    let done = run(show).and_then(|started| {
        if !started && show {
            ipc::send(&paths::socket(), &ipc::Request::Input)?;
        }
        Ok(())
    });
    if let Err(error) = done {
        // There is no console to print to.
        let _ = sdich_platform::windows::session::notify(&format!("{error:#}"));
        std::process::exit(1);
    }
}

/// Runs until sdich quits. False when it runs already. `show` opens the window at the start.
#[cfg(not(target_os = "macos"))]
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

    gpui_kit::application()
        .with_assets(style::Icons)
        // The process waits for hotkeys without any window.
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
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

#[cfg(target_os = "macos")]
fn main() {
    eprintln!("sdich has no window for this system yet. The sdich command line works.");
}
