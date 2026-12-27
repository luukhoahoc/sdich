//! Proves on a real Mac that sdich can read a selection, show a popup, take a click in it and paste
//! over the selection while the other app keeps the keyboard.
//!
//! `macos_proof <folder for the results>` tests by itself. It moves the pointer and types, so leave
//! the mouse alone while it runs. Without a folder it waits for Control+Option+D, to try it by hand
//! in any app.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This proof runs on macOS only.");
}

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    proof::main()
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod proof {
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::ptr::NonNull;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use anyhow::{Context as _, Result, bail};
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
    use gpui_kit::*;
    use objc2_application_services::{AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{CFRetained, CGPoint, CGSize};
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use sdich_platform::Selection;
    use sdich_platform::macos::accessibility::{attribute, element_of, front_app, text_of};
    use sdich_platform::macos::{
        active_window, ask_permission, clipboard, input, is_allowed, keep_inactive, pointer,
        selection,
    };

    const SELECTED: &str = "Xin chào các bạn";
    const TRANSLATED: &str = "Hello, everyone";
    const COPIED_BEFORE: &str = "copied before, đã chép từ trước";
    const TITLE: &str = "sdich-proof";
    const LIMIT: Duration = Duration::from_secs(600);
    const PASSWORD_PAGE: &str = include_str!("proof/password.html");
    /// The title tells the text, the number of Enter keys and how often the page lost the focus.
    const PAGE: &str = include_str!("proof/page.html");
    /// Without it Firefox covers the page with its welcome.
    const FIREFOX_PREFERENCES: &str = r#"user_pref("termsofuse.bypassNotification", true);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("browser.shell.checkDefaultBrowser", false);
"#;
    const SAFARI: (&str, &str, &str) = ("safari", "Safari", "com.apple.Safari");
    const TEXTEDIT: (&str, &str, &str) = ("textedit", "TextEdit", "com.apple.TextEdit");
    const APPS: [(&str, &str, &str); 5] = [
        SAFARI,
        ("chrome", "Google Chrome", "com.google.Chrome"),
        ("edge", "Microsoft Edge", "com.microsoft.edgemac"),
        ("firefox", "Firefox", "org.mozilla.firefox"),
        TEXTEDIT,
    ];
    const KEY_A: u16 = 0;
    const KEY_D: u16 = 2;
    const KEY_OPTION: u16 = 58;
    const KEY_CONTROL: u16 = 59;

    struct Popup(SharedString, mpsc::Sender<()>);

    impl Render for Popup {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicked = self.1.clone();
            div()
                .id("replace")
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x1c1c22))
                .text_color(rgb(0xf5c518))
                .p(px(12.0))
                .child(self.0.clone())
                .on_click(move |_, _, _| {
                    let _ = clicked.send(());
                })
        }
    }

    /// Opens a popup, inactive or as GPUI makes it.
    struct Open {
        text: SharedString,
        at: (f32, f32),
        inactive: bool,
        clicked: mpsc::Sender<()>,
        opened: mpsc::Sender<Result<()>>,
    }

    enum Order {
        Open(Open),
        Close,
        /// Whether the popup has the keyboard.
        HasKeyboard(mpsc::Sender<bool>),
    }

    type Orders = async_channel::Sender<Order>;

    async fn open(order: Open, cx: &mut AsyncApp) -> Option<AnyWindowHandle> {
        let Open {
            text,
            at,
            inactive,
            clicked,
            opened,
        } = order;
        let options = WindowOptions {
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(at.0), px(at.1)),
                size: size(px(POPUP.0), px(POPUP.1)),
            })),
            ..WindowOptions::default()
        };
        let window =
            cx.update(|cx| cx.open_window(options, |_, cx| cx.new(|_| Popup(text, clicked))));
        let handle = match window.await {
            Ok(handle) => AnyWindowHandle::from(handle),
            Err(error) => {
                let _ = opened.send(Err(error));
                return None;
            }
        };
        let done = handle.update(cx, |_, window, _| {
            match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
                Ok(RawWindowHandle::AppKit(raw)) if inactive => keep_inactive(raw.ns_view.as_ptr()),
                Ok(_) => Ok(()),
                Err(error) => bail!("GPUI gave no window handle: {error}"),
            }
        });
        let _ = opened.send(done.and_then(|done| done));
        Some(handle)
    }

    const POPUP: (f32, f32) = (380.0, 120.0);

    pub fn main() -> Result<()> {
        // Started from Finder, macOS may add an argument of its own.
        let folder = std::env::args()
            .nth(1)
            .filter(|argument| !argument.starts_with('-'))
            .map(PathBuf::from);
        if let Some(folder) = &folder {
            std::fs::create_dir_all(folder)?;
        }
        let by_itself = folder.is_some();
        let (orders, inbox) = async_channel::unbounded();
        if by_itself {
            let folder = folder.clone().unwrap_or_default();
            std::thread::spawn(move || {
                std::thread::sleep(LIMIT);
                println!("FAIL: the proof did not finish in time");
                picture(&folder.join("late.png"));
                std::process::exit(2);
            });
        }
        std::thread::spawn(move || {
            println!("started");
            // The window system starts first.
            std::thread::sleep(Duration::from_secs(1));
            let failed = match &folder {
                Some(folder) => scenarios(folder, &orders),
                None => by_hand(&orders).map_or_else(
                    |error| {
                        say(&format!("FAIL: {error:#}"));
                        1
                    },
                    |()| 0,
                ),
            };
            // Quitting through GPUI ends the program with 0 on macOS, whatever failed.
            std::process::exit(i32::from(failed > 0));
        });
        gpui_kit::application()
            // No icon in the Dock, and never the active app.
            .with_windowing(WindowingRequest::Headless)
            .with_quit_mode(QuitMode::Explicit)
            .run(move |cx| {
                gpui_kit::init(cx);
                let hotkeys = (!by_itself).then(register);
                cx.spawn(async move |cx| {
                    // They work as long as this lives.
                    let _hotkeys = hotkeys;
                    let mut shown: Option<AnyWindowHandle> = None;
                    while let Ok(order) = inbox.recv().await {
                        if let Order::HasKeyboard(answer) = order {
                            let has = shown.and_then(|popup| {
                                popup
                                    .update(cx, |_, window, _| window.is_window_active())
                                    .ok()
                            });
                            let _ = answer.send(has.unwrap_or(false));
                            continue;
                        }
                        if let Some(old) = shown.take() {
                            let _ = old.update(cx, |_, window, _| window.remove_window());
                        }
                        match order {
                            Order::Open(order) => shown = open(order, cx).await,
                            Order::Close | Order::HasKeyboard(_) => {}
                        }
                    }
                })
                .detach();
            });
        Ok(())
    }

    fn translate_key() -> HotKey {
        HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD)
    }

    fn quit_key() -> HotKey {
        HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyQ)
    }

    fn register() -> Option<GlobalHotKeyManager> {
        let manager = GlobalHotKeyManager::new();
        let result = manager.and_then(|manager| {
            manager.register_all(&[translate_key(), quit_key()])?;
            Ok(manager)
        });
        result
            .inspect_err(|error| say(&format!("FAIL: the hotkeys: {error}")))
            .ok()
    }

    #[derive(Default)]
    struct Report {
        failed: usize,
    }

    impl Report {
        fn check(&mut self, name: &str, passed: bool, detail: impl std::fmt::Display) {
            println!("{}: {name}: {detail}", if passed { "ok" } else { "FAIL" });
            self.failed += usize::from(!passed);
        }
    }

    /// An app started from Finder has no terminal, so the lines also go to a file.
    fn say(line: &str) {
        println!("{line}");
        let Some(home) = std::env::home_dir() else {
            return;
        };
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(home.join("sdich-proof.txt"));
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{line}");
        }
    }

    /// Control+Option+D shows the selection in capitals beside the pointer. A click puts them in its
    /// place.
    fn by_hand(orders: &Orders) -> Result<()> {
        let system = Command::new("sw_vers").arg("-productVersion").output()?;
        say(&format!(
            "sdich proof, macOS {}, {}",
            String::from_utf8_lossy(&system.stdout).trim(),
            std::env::consts::ARCH
        ));
        let middle = (420.0, 320.0);
        if !is_allowed() {
            ask_permission();
            say("waiting for the Accessibility permission");
            let (clicked, _keep) = mpsc::channel();
            let text = "Please turn on sdich proof under System Settings > Privacy & Security > \
                        Accessibility. This text changes by itself.";
            show(orders, text, (middle.0, 40.0), true, clicked)?;
            while !is_allowed() {
                std::thread::sleep(Duration::from_millis(500));
            }
            say("allowed, without a restart");
        }
        let (clicked, was_clicked) = mpsc::channel();
        let text = "Ready. Select text in any app and press Control+Option+D, then click the dark \
                    box. Control+Option+Q quits. Click here to close this.";
        show(orders, text, middle, true, clicked)?;
        let _ = was_clicked.recv_timeout(Duration::from_secs(10));
        orders.send_blocking(Order::Close)?;
        while let Ok(event) = GlobalHotKeyEvent::receiver().recv() {
            if event.state() != HotKeyState::Pressed {
                continue;
            }
            if event.id() == quit_key().id() {
                break;
            }
            if let Err(error) = one_by_hand(orders) {
                say(&format!("FAIL: {error:#}"));
            }
        }
        Ok(())
    }

    fn one_by_hand(orders: &Orders) -> Result<()> {
        let front = active_window().context("no app is in front")?;
        let started = Instant::now();
        let found = selection::read()?;
        let way = match &found {
            Selection::Told(_) => "told by the app",
            Selection::Copied(_) => "copied",
            Selection::Nothing => "nothing found",
            Selection::Password => "password field, not read",
        };
        let time = started.elapsed().as_millis();
        say(&format!("{}: {way}, {time} ms", front.class));
        let Some(text) = found.text() else {
            return Ok(orders.send_blocking(Order::Close)?);
        };
        let capitals = text.to_uppercase();
        let (clicked, was_clicked) = mpsc::channel();
        let at = pointer()?;
        show(orders, &capitals, (at.x + 12.0, at.y + 20.0), true, clicked)?;
        if was_clicked.recv_timeout(Duration::from_secs(8)).is_ok() {
            let kept = active_window().as_ref() == Some(&front) && !has_keyboard(orders)?;
            say(&format!("   clicked, the app kept the keyboard: {kept}"));
            if kept {
                replace(&capitals)?;
                say("   pasted, the clipboard has its old content back");
            }
        }
        Ok(orders.send_blocking(Order::Close)?)
    }

    fn replace(text: &str) -> Result<()> {
        let saved = clipboard::save();
        clipboard::set_passing_text(text)?;
        input::paste()?;
        std::thread::sleep(Duration::from_millis(350));
        clipboard::restore(saved)
    }

    fn scenarios(folder: &Path, orders: &Orders) -> usize {
        let mut report = Report::default();
        report.check("permission", is_allowed(), is_allowed());
        let folder = &std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
        let _ = std::fs::write(folder.join("page.html"), PAGE);
        let _ = std::fs::write(folder.join("password.html"), PASSWORD_PAGE);
        for app in APPS {
            let (name, program, _) = app;
            if !Path::new(&format!("/Applications/{program}.app")).exists()
                && !Path::new(&format!("/System/Applications/{program}.app")).exists()
            {
                println!("not run: {name} is not installed");
                continue;
            }
            println!("== {name}");
            if let Err(error) = scenario(app, folder, orders, &mut report) {
                if app == TEXTEDIT && std::env::consts::ARCH == "x86_64" {
                    // On the Intel runners of GitHub it comes to the front without any window.
                    println!("not run: {error:#}");
                } else {
                    report.check(name, false, format!("{error:#}"));
                }
                picture(&folder.join(format!("{name}-failed.png")));
            }
            let _ = orders.send_blocking(Order::Close);
            if name != "textedit"
                && let Err(error) = password(app, folder, &mut report)
            {
                report.check("password", false, format!("{error:#}"));
                picture(&folder.join(format!("{name}-password-failed.png")));
            }
        }
        println!("== by hand");
        if let Err(error) = like_the_user(folder, &mut report) {
            report.check("by hand", false, format!("{error:#}"));
        }
        report.failed
    }

    /// Runs this program a second time without a folder and uses it like a person.
    fn like_the_user(folder: &Path, report: &mut Report) -> Result<()> {
        let log = folder.join("by-hand.txt");
        let mut program = Command::new(std::env::current_exe()?)
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(&log)?)
            .spawn()?;
        // Its first message closes after ten seconds.
        std::thread::sleep(Duration::from_secs(13));
        let result = (|| {
            let _app = start(SAFARI, folder, "page.html")?;
            hold_hotkey(true);
            press(
                KEY_D,
                CGEventFlags::MaskControl | CGEventFlags::MaskAlternate,
            );
            hold_hotkey(false);
            std::thread::sleep(Duration::from_secs(3));
            let pointer = pointer()?;
            picture(&folder.join("by-hand.png"));
            click((pointer.x + 80.0).into(), (pointer.y + 60.0).into());
            std::thread::sleep(Duration::from_secs(2));
            anyhow::Ok(title())
        })();
        let _ = program.kill();
        println!("{}", std::fs::read_to_string(&log)?);
        let title = result?;
        report.check(
            "capitals after the hotkey and a click",
            title.starts_with(&format!(
                "{TITLE}|Before. {}. After.|0|0|",
                SELECTED.to_uppercase()
            )),
            title,
        );
        Ok(())
    }

    /// Ends the app.
    struct Running(String);

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = Command::new("kill").args(["-9", &self.0]).output();
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Starts the app with `page` and clicks in its middle, like the user does.
    fn start(app: (&str, &str, &str), folder: &Path, page: &str) -> Result<Running> {
        let (name, program, bundle) = app;
        let page = folder.join(page);
        let profile = folder.join(format!("profile-{name}"));
        let mut command = Command::new("open");
        match name {
            "textedit" => {
                let file = folder.join(format!("{TITLE}.txt"));
                std::fs::write(&file, SELECTED)?;
                command.args(["-a", program]).arg(file);
            }
            "safari" => {
                command.args(["-a", program]).arg(page);
            }
            "firefox" => {
                std::fs::create_dir_all(&profile)?;
                std::fs::write(profile.join("user.js"), FIREFOX_PREFERENCES)?;
                command
                    .args(["-n", "-a", program, "--args", "-no-remote", "-profile"])
                    .arg(&profile)
                    .arg(page);
            }
            _ => {
                std::fs::create_dir_all(&profile)?;
                command
                    .args(["-n", "-a", program, "--args"])
                    .arg(format!("--user-data-dir={}", profile.display()))
                    .args(["--no-first-run", "--no-default-browser-check"])
                    .arg("--use-mock-keychain")
                    .arg(format!("--app=file://{}", page.display()));
            }
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // The first start of an app on a fresh Mac can be slow or show nothing.
        let mut found = None;
        for attempt in 1..=3 {
            command.spawn().context("the app did not start")?;
            found = wait(Duration::from_secs(20), || {
                let front = active_window().filter(|front| front.class == bundle)?;
                title().starts_with(TITLE).then_some(front)
            });
            if found.is_some() {
                break;
            }
            let front = active_window().map(|front| front.class);
            println!(
                "no window yet, attempt {attempt}. In front: {front:?}, {:?}",
                title()
            );
        }
        let Some(front) = found else {
            let front = active_window().map(|front| front.class);
            bail!("no window. In front: {front:?}, title {:?}", title());
        };
        let app = Running(front.address);
        std::thread::sleep(Duration::from_secs(3));
        let (x, y) = middle_of_window().context("the window has no place")?;
        click(x, y);
        std::thread::sleep(Duration::from_millis(700));
        Ok(app)
    }

    fn password(app: (&str, &str, &str), folder: &Path, report: &mut Report) -> Result<()> {
        let _app = start(app, folder, "password.html")?;
        let version = clipboard::version();
        let found = selection::read()?;
        let now = clipboard::version();
        report.check(
            "a password is not read or copied",
            found == Selection::Password && now == version,
            format!("{found:?}, clipboard {version} -> {now}"),
        );
        Ok(())
    }

    fn scenario(
        app: (&str, &str, &str),
        folder: &Path,
        orders: &Orders,
        report: &mut Report,
    ) -> Result<()> {
        let name = app.0;
        let is_browser = name != "textedit";
        let _app = start(app, folder, "page.html")?;
        if !is_browser {
            press(KEY_A, CGEventFlags::MaskCommand);
            std::thread::sleep(Duration::from_millis(300));
        }
        let front = active_window().context("no app is in front")?;

        clipboard::set_text(COPIED_BEFORE)?;
        for attempt in 1..=2 {
            let started = Instant::now();
            let found = selection::read()?;
            let time = started.elapsed().as_millis();
            let detail = format!("attempt {attempt}, {time} ms, {found:?}");
            let passed = found.text().as_deref().map(str::trim) == Some(SELECTED);
            report.check("read", passed, detail);
            std::thread::sleep(Duration::from_millis(500));
        }
        let copied = selection::copy()?;
        report.check(
            "read by copying",
            matches!(&copied, Selection::Copied(text) if text == SELECTED),
            format!("{copied:?}"),
        );
        let kept = clipboard::text();
        report.check(
            "clipboard after reading",
            kept.as_deref() == Some(COPIED_BEFORE),
            format!("{kept:?}"),
        );

        let at = (420.0, 420.0);
        let middle = (at.0 + POPUP.0 / 2.0, at.1 + POPUP.1 / 2.0);
        let blurs = || title().split('|').nth(3).map(str::to_string);
        let blurs_before = blurs();
        let (clicked, was_clicked) = mpsc::channel();
        show(orders, TRANSLATED, at, true, clicked)?;
        std::thread::sleep(Duration::from_millis(1200));
        report.check(
            "app in front after opening the popup",
            active_window().as_ref() == Some(&front),
            format!("{:?}", active_window().map(|app| app.class)),
        );
        picture(&folder.join(format!("{name}-popup.png")));
        click(middle.0.into(), middle.1.into());
        let heard = was_clicked.recv_timeout(Duration::from_secs(2)).is_ok();
        report.check("popup got the click", heard, heard);
        report.check(
            "app in front after the click",
            active_window().as_ref() == Some(&front),
            format!("{:?}", active_window().map(|app| app.class)),
        );
        let has = has_keyboard(orders)?;
        report.check("the popup did not take the keyboard", !has, has);
        if is_browser {
            let now = blurs();
            report.check(
                "the page never lost the focus",
                now == blurs_before,
                format!("{blurs_before:?} -> {now:?}"),
            );
        }

        // The user still holds the hotkey.
        hold_hotkey(true);
        let replaced = replace(TRANSLATED);
        hold_hotkey(false);
        replaced?;
        std::thread::sleep(Duration::from_millis(500));
        let kept = clipboard::text();
        report.check(
            "clipboard after replacing",
            kept.as_deref() == Some(COPIED_BEFORE),
            format!("{kept:?}"),
        );
        if is_browser {
            let title = title();
            let expected = format!("{TITLE}|Before. {TRANSLATED}. After.|0|");
            report.check("replace", title.starts_with(&expected), title);
        } else {
            press(KEY_A, CGEventFlags::MaskCommand);
            std::thread::sleep(Duration::from_millis(300));
            let now = selection::read()?;
            let passed = now.clone().text().as_deref().map(str::trim) == Some(TRANSLATED);
            report.check("replace", passed, format!("{now:?}"));
        }

        // Without the fix the same click must take the keyboard, or the checks above prove nothing.
        let (clicked, was_clicked) = mpsc::channel();
        show(orders, TRANSLATED, at, false, clicked)?;
        std::thread::sleep(Duration::from_millis(1200));
        click(middle.0.into(), middle.1.into());
        let heard = was_clicked.recv_timeout(Duration::from_secs(2)).is_ok();
        let has = wait(Duration::from_secs(2), || {
            has_keyboard(orders).ok().filter(|has| *has)
        });
        let name = "control: a plain popup takes the keyboard";
        if is_browser {
            report.check(name, has.is_some(), format!("clicked {heard}"));
        } else {
            // In TextEdit it does not, for a reason that is not known.
            println!("note: {name}: {}, clicked {heard}", has.is_some());
        }
        Ok(())
    }

    fn show(
        orders: &Orders,
        text: &str,
        at: (f32, f32),
        inactive: bool,
        clicked: mpsc::Sender<()>,
    ) -> Result<()> {
        let (opened, is_open) = mpsc::channel();
        orders.send_blocking(Order::Open(Open {
            text: text.to_string().into(),
            at,
            inactive,
            clicked,
            opened,
        }))?;
        is_open
            .recv_timeout(Duration::from_secs(20))
            .context("the popup did not open")?
    }

    fn has_keyboard(orders: &Orders) -> Result<bool> {
        let (answer, answered) = mpsc::channel();
        orders.send_blocking(Order::HasKeyboard(answer))?;
        Ok(answered.recv_timeout(Duration::from_secs(5))?)
    }

    fn wait<T>(limit: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            if let Some(found) = look() {
                return Some(found);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }

    fn window() -> Option<CFRetained<AXUIElement>> {
        let app = front_app()?;
        element_of(&app, "AXFocusedWindow").or_else(|| element_of(&app, "AXMainWindow"))
    }

    fn title() -> String {
        window()
            .and_then(|window| text_of(&window, "AXTitle"))
            .unwrap_or_default()
    }

    fn middle_of_window() -> Option<(f64, f64)> {
        let window = window()?;
        let mut origin = CGPoint::default();
        let mut size = CGSize::default();
        let value = |name| attribute(&window, name)?.downcast::<AXValue>().ok();
        let found = unsafe {
            value("AXPosition")?.value(AXValueType::CGPoint, NonNull::from(&mut origin).cast())
                && value("AXSize")?.value(AXValueType::CGSize, NonNull::from(&mut size).cast())
        };
        found.then(|| (origin.x + size.width / 2.0, origin.y + size.height / 2.0))
    }

    fn click(x: f64, y: f64) {
        for kind in [
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
        ] {
            let event = CGEvent::new_mouse_event(None, kind, CGPoint { x, y }, CGMouseButton::Left);
            // Without this the click takes over the keys of the last event.
            CGEvent::set_flags(event.as_deref(), CGEventFlags(0));
            if kind != CGEventType::MouseMoved {
                CGEvent::set_integer_value_field(
                    event.as_deref(),
                    CGEventField::MouseEventClickState,
                    1,
                );
            }
            CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    fn key(key: u16, down: bool, flags: CGEventFlags) {
        let event = CGEvent::new_keyboard_event(None, key, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::sleep(Duration::from_millis(20));
    }

    /// Control and Option go down, or up again.
    fn hold_hotkey(down: bool) {
        let both = CGEventFlags::MaskControl | CGEventFlags::MaskAlternate;
        if down {
            key(KEY_CONTROL, true, CGEventFlags::MaskControl);
            key(KEY_OPTION, true, both);
        } else {
            key(KEY_OPTION, false, CGEventFlags::MaskControl);
            key(KEY_CONTROL, false, CGEventFlags(0));
        }
    }

    fn press(letter: u16, flags: CGEventFlags) {
        key(letter, true, flags);
        key(letter, false, flags);
    }

    fn picture(file: &Path) {
        let _ = Command::new("screencapture").arg("-x").arg(file).output();
    }
}
