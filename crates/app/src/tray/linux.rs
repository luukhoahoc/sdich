//! The icon in the system tray, and notifications.

use std::process::{Command, Stdio};
use std::sync::mpsc;

use ksni::blocking::TrayMethods as _;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, ToolTip};
use sdich_core::ipc::Request;

use crate::text::tr;

struct Item {
    smart: bool,
    /// Gets what a click asks for.
    asked: async_channel::Sender<Request>,
}

impl Item {
    fn ask(&self, request: Request) {
        let _ = self.asked.send_blocking(request);
    }
}

fn item(label: &str, request: Request) -> MenuItem<Item> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |tray: &mut Item, _| tray.ask(request.clone())),
        ..StandardItem::default()
    }
    .into()
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "sdich".into()
    }

    fn title(&self) -> String {
        "sdich".into()
    }

    fn icon_name(&self) -> String {
        "sdich".into()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "sdich".into(),
            description: if self.smart {
                tr("Smart editing is on", "Chỉnh sửa thông minh đang bật").into()
            } else {
                String::new()
            },
            ..ToolTip::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        self.ask(Request::Input);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            item(tr("Open the window", "Mở cửa sổ dịch"), Request::Input),
            CheckmarkItem {
                label: tr("Smart editing", "Chỉnh sửa thông minh").into(),
                checked: self.smart,
                activate: Box::new(|tray: &mut Self, _| tray.ask(Request::Smart { on: None })),
                ..CheckmarkItem::default()
            }
            .into(),
            item(tr("Settings", "Cài đặt"), Request::Settings),
            MenuItem::Separator,
            item(tr("Quit", "Thoát"), Request::Quit),
        ]
    }
}

pub struct Tray(mpsc::Sender<bool>);

impl Tray {
    /// Shows the icon. Without a session bus there is none.
    pub fn start(asked: async_channel::Sender<Request>) -> Self {
        let (sender, changes) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok(smart) = changes.recv() else { return };
            // A bar that starts later than sdich still gets the icon.
            let tray = Item { smart, asked }.assume_sni_available(true).spawn();
            let Ok(tray) = tray else { return };
            while let Ok(smart) = changes.recv() {
                tray.update(|tray| tray.smart = smart);
            }
        });
        Self(sender)
    }

    /// Shows whether smart editing is on, and follows the language of the interface.
    pub fn show(&self, smart: bool) {
        let _ = self.0.send(smart);
    }
}

/// Shows a short message on the desktop. It never holds text of the user.
pub fn notify(message: &str) {
    let started = Command::new("notify-send")
        .args(["--app-name=sdich", "--icon=sdich", "--transient", "sdich"])
        .arg(message)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut process) = started {
        std::thread::spawn(move || process.wait());
    }
}
