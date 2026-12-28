//! The icon beside the clock on Windows and in the menu bar of macOS. It lives on the main thread,
//! whose messages it needs.

use std::sync::Arc;

use sdich_core::ipc::Request;
#[cfg(target_os = "macos")]
use sdich_platform::macos::session;
#[cfg(windows)]
use sdich_platform::windows::session;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
#[cfg(windows)]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

use crate::text::tr;

/// The number of the icon in the program, see `build.rs`.
#[cfg(windows)]
const ICON: u16 = 1;
/// The width and height of `assets/sdich-menubar.rgba`, which is made from the drawing beside it:
/// `rsvg-convert -w 36 -h 36 sdich-menubar.svg | magick png:- -depth 8 rgba:sdich-menubar.rgba`
#[cfg(target_os = "macos")]
const ICON: u32 = 36;

pub struct Tray(Option<Shown>);

struct Shown {
    icon: TrayIcon,
    open: MenuItem,
    smart: CheckMenuItem,
    settings: MenuItem,
    quit: MenuItem,
}

impl Shown {
    fn new(asked: async_channel::Sender<Request>) -> anyhow::Result<Self> {
        let item = |id: &str| MenuItem::with_id(id, "", true, None);
        let (open, settings, quit) = (item("open"), item("settings"), item("quit"));
        let smart = CheckMenuItem::with_id("smart", "", true, false, None);
        let line = PredefinedMenuItem::separator();
        let menu = Menu::with_items(&[&open, &smart, &settings, &line, &quit])?;
        let builder = TrayIconBuilder::new().with_menu(Box::new(menu));
        // A left click opens the window, as on Linux.
        #[cfg(windows)]
        let builder = builder
            .with_icon(Icon::from_resource(ICON, None)?)
            .with_menu_on_left_click(false);
        // In the menu bar a click opens the menu, and macOS gives the drawing the colour of the bar.
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(Icon::from_rgba(
            include_bytes!("../../../../assets/sdich-menubar.rgba").to_vec(),
            ICON,
            ICON,
        )?);
        let icon = builder.build()?;
        #[cfg(windows)]
        {
            let clicked = asked.clone();
            TrayIconEvent::set_event_handler(Some(move |event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let _ = clicked.send_blocking(Request::Input);
                }
            }));
        }
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let request = match event.id.0.as_str() {
                "open" => Request::Input,
                "smart" => Request::Smart { on: None },
                "settings" => Request::Settings,
                _ => Request::Quit,
            };
            let _ = asked.send_blocking(request);
        })));
        Ok(Self {
            icon,
            open,
            smart,
            settings,
            quit,
        })
    }
}

impl Tray {
    /// Shows the icon. Without a taskbar there is none.
    pub fn start(asked: async_channel::Sender<Request>) -> Self {
        Self(Shown::new(asked).ok())
    }

    /// Shows whether smart editing is on, and follows the language of the interface.
    pub fn show(&self, smart: bool) {
        let Some(shown) = &self.0 else { return };
        shown.open.set_text(tr("Open the window", "Mở cửa sổ dịch"));
        shown
            .smart
            .set_text(tr("Smart editing", "Chỉnh sửa thông minh"));
        shown.smart.set_checked(smart);
        shown.settings.set_text(tr("Settings", "Cài đặt"));
        shown.quit.set_text(tr("Quit", "Thoát"));
        let _ = shown.icon.set_tooltip(Some(if smart {
            tr(
                "sdich: smart editing is on",
                "sdich: chỉnh sửa thông minh đang bật",
            )
        } else {
            "sdich"
        }));
    }
}

/// Shows a short message on the desktop. It never holds text of the user.
pub fn notify(message: &str) {
    let message = message.to_string();
    std::thread::spawn(move || {
        let _ = session::notify(&message);
    });
}
