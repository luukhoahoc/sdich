//! The background process of sdich. It owns the windows and answers the command line.

#[cfg(target_os = "linux")]
mod choice;
#[cfg(target_os = "linux")]
mod daemon;
#[cfg(target_os = "linux")]
mod hotkeys;
#[cfg(target_os = "linux")]
mod hotkeys_view;
#[cfg(target_os = "linux")]
mod icon;
#[cfg(target_os = "linux")]
mod popup;
#[cfg(target_os = "linux")]
mod providers;
#[cfg(target_os = "linux")]
mod server;
#[cfg(target_os = "linux")]
mod settings;
#[cfg(target_os = "linux")]
mod style;
#[cfg(target_os = "linux")]
mod text;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    use std::sync::Arc;

    use gpui_kit::{AppContext as _, QuitMode};
    use sdich_core::{ipc::Request, keystore, log::Log, paths, translator::Translator};

    let Some(server) = server::Server::bind(&paths::socket())? else {
        eprintln!("sdich is already running");
        return Ok(());
    };
    let translator = Translator::open(
        paths::config_dir(),
        Log::new(paths::state_dir()),
        keystore::open(),
    )?;
    let hyprland = sdich_platform::hyprland::Hyprland::discover()?;
    let (sender, receiver) = async_channel::unbounded();

    gpui_kit::application()
        .with_assets(style::Icons)
        // The process waits for hotkeys without any window.
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            let daemon = cx.new(|cx| daemon::Daemon::new(Arc::new(translator), hyprland, cx));
            server.listen(sender);
            cx.spawn(async move |cx| {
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
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("sdich has no window for this system yet. The sdich command line works.");
}
