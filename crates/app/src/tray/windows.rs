//! The icon beside the clock. It lives on the main thread, whose messages it needs.

use std::sync::Arc;

use sdich_core::ipc::Request;
use sdich_platform::windows::session;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::text::tr;

/// The number of the icon in the program, see `build.rs`.
const ICON: u16 = 1;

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
        let icon = TrayIconBuilder::new()
            .with_icon(Icon::from_resource(ICON, None)?)
            .with_menu(Box::new(menu))
            // A left click opens the window, as on Linux.
            .with_menu_on_left_click(false)
            .build()?;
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
