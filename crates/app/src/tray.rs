//! The icon in the system tray, and notifications.

use std::process::{Command, Stdio};
use std::sync::mpsc;

use ksni::blocking::TrayMethods as _;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, ToolTip};
use sdich_core::ipc::Request;

use crate::text::tr;

struct Tray {
    smart: bool,
    /// Gets what a click asks for.
    asked: async_channel::Sender<Request>,
}

impl Tray {
    fn ask(&self, request: Request) {
        let _ = self.asked.send_blocking(request);
    }
}

fn item(label: &str, request: Request) -> MenuItem<Tray> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |tray: &mut Tray, _| tray.ask(request.clone())),
        ..StandardItem::default()
    }
    .into()
}

impl ksni::Tray for Tray {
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

/// Shows the icon. What is sent to the answer says whether smart editing is on, and also makes the
/// menu follow the language of the interface. Without a session bus there is no icon.
pub fn start(asked: async_channel::Sender<Request>) -> mpsc::Sender<bool> {
    let (sender, changes) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok(smart) = changes.recv() else { return };
        // A bar that starts later than sdich still gets the icon.
        let tray = Tray { smart, asked }.assume_sni_available(true).spawn();
        let Ok(tray) = tray else { return };
        while let Ok(smart) = changes.recv() {
            tray.update(|tray| tray.smart = smart);
        }
    });
    sender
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
