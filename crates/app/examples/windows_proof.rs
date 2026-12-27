//! Proves on a real Windows desktop that sdich can read a selection, show a popup, take a click in it
//! and paste over the selection while the other app keeps the keyboard.
//!
//! `windows_proof <folder for the results>` tests by itself. It moves the pointer and types, so leave
//! the mouse alone while it runs. `windows_proof` without a folder waits for Ctrl+Alt+D, to try it by
//! hand in any app.

#[cfg(not(windows))]
fn main() {
    eprintln!("This proof runs on Windows only.");
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    proof::main()
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod proof {
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use anyhow::{Context as _, Result, bail};
    use gpui_kit::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use sdich_platform::windows::selection::{self, Selection};
    use sdich_platform::windows::{active_window, clipboard, input, keep_inactive};
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
        KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEINPUT, RegisterHotKey, SendInput, VIRTUAL_KEY, VK_A, VK_CONTROL,
        VK_D, VK_LMENU,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetMessageW, GetWindowRect, GetWindowTextW, IsWindowVisible, MSG,
        PostMessageW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetCursorPos, SetWindowPos,
        WM_CLOSE, WM_HOTKEY, WindowFromPoint,
    };
    use windows::core::BOOL;

    const SELECTED: &str = "Xin chào các bạn";
    const TRANSLATED: &str = "Hello, everyone";
    const COPIED_BEFORE: &str = "copied before, đã chép từ trước";
    const TITLE: &str = "sdich-proof";
    const LIMIT: Duration = Duration::from_secs(300);
    /// The title tells the text, the number of Enter keys and how often the page lost the focus.
    const PASSWORD_PAGE: &str = r#"<!doctype html><title>sdich-proof</title>
<body style="margin:0"><input id="t" type="password" value="not-a-real-password" style="width:100vw;height:100vh">
<script>const t = document.getElementById("t"); t.onmouseup = () => setTimeout(() => t.select(), 0);</script>"#;
    /// Without it Firefox covers the page with its welcome.
    const FIREFOX_PREFERENCES: &str = r#"user_pref("termsofuse.bypassNotification", true);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("browser.shell.checkDefaultBrowser", false);
"#;
    const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>sdich-proof</title>
<body style="margin:0"><textarea id="t" style="width:100vw;height:100vh;font-size:24px">Before. Xin chào các bạn. After.</textarea>
<script>
const t = document.getElementById("t"); let enters = 0, blurs = 0;
const show = () => document.title = `sdich-proof|${t.value}|${enters}|${blurs}|`;
t.onmouseup = () => setTimeout(() => { t.focus(); t.setSelectionRange(8, 24); show(); }, 0);
t.oninput = show; t.onkeydown = e => { if (e.key === "Enter") enters++; show(); };
window.onblur = () => { blurs++; show(); };
show();
</script>"#;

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

    /// Opens a popup, inactive or as GPUI makes it, and tells its window.
    struct Open {
        text: SharedString,
        inactive: bool,
        clicked: mpsc::Sender<()>,
        opened: mpsc::Sender<Result<isize>>,
    }

    enum Order {
        Open(Open),
        Close,
        Quit,
    }

    async fn open(order: Open, cx: &mut AsyncApp) -> Option<AnyWindowHandle> {
        let Open {
            text,
            inactive,
            clicked,
            opened,
        } = order;
        let options = WindowOptions {
            titlebar: None,
            focus: false,
            kind: WindowKind::PopUp,
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(420.0), px(420.0)),
                size: size(px(320.0), px(120.0)),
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
        let id = handle.update(cx, |_, window, _| {
            match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
                Ok(RawWindowHandle::Win32(raw)) => Ok(raw.hwnd.get()),
                _ => bail!("GPUI gave no window handle"),
            }
        });
        let id = id.and_then(|id| id).and_then(|id| {
            if inactive {
                keep_inactive(id)?;
            }
            Ok(id)
        });
        let _ = opened.send(id);
        Some(handle)
    }

    pub fn main() -> Result<()> {
        let folder = std::env::args().nth(1).map(PathBuf::from);
        if let Some(folder) = &folder {
            std::fs::create_dir_all(folder)?;
        }
        let (orders, inbox) = async_channel::unbounded();
        let (done, result) = mpsc::channel();
        let by_itself = folder.is_some();
        std::thread::spawn(move || {
            if !by_itself {
                return;
            }
            std::thread::sleep(LIMIT);
            println!("FAIL: the proof did not finish in time");
            std::process::exit(2);
        });
        std::thread::spawn(move || {
            println!("started");
            // The window system starts first.
            std::thread::sleep(Duration::from_secs(1));
            let failed = match &folder {
                Some(folder) => scenarios(folder, &orders),
                None => by_hand(&orders).map_or_else(
                    |error| {
                        println!("FAIL: {error:#}");
                        1
                    },
                    |()| 0,
                ),
            };
            let _ = done.send(failed);
            let _ = orders.send_blocking(Order::Quit);
        });
        gpui_kit::application()
            .with_quit_mode(QuitMode::Explicit)
            .run(move |cx| {
                gpui_kit::init(cx);
                cx.spawn(async move |cx| {
                    let mut shown: Option<AnyWindowHandle> = None;
                    while let Ok(order) = inbox.recv().await {
                        if let Some(old) = shown.take() {
                            let _ = old.update(cx, |_, window, _| window.remove_window());
                        }
                        match order {
                            Order::Open(order) => shown = open(order, cx).await,
                            Order::Close => {}
                            Order::Quit => {
                                cx.update(|cx| cx.quit());
                                return;
                            }
                        }
                    }
                })
                .detach();
            });
        match result.try_recv() {
            Ok(0) => Ok(()),
            Ok(failed) => bail!("{failed} checks failed"),
            Err(_) => bail!("the proof did not finish"),
        }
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

    /// Ctrl+Alt+D shows the selection in capitals beside the pointer. A click puts them in its place.
    fn by_hand(orders: &async_channel::Sender<Order>) -> Result<()> {
        unsafe {
            RegisterHotKey(
                None,
                1,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                u32::from(b'D'),
            )
        }
        .context("another program holds Ctrl+Alt+D")?;
        println!("Select text in any app and press Ctrl+Alt+D. Then click the dark popup.");
        println!("The text must turn into CAPITALS, and the app must keep the focus.");
        println!("Close this window to stop.\n");
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
            if message.message == WM_HOTKEY
                && let Err(error) = one_by_hand(orders)
            {
                println!("FAIL: {error:#}");
            }
        }
        Ok(())
    }

    fn one_by_hand(orders: &async_channel::Sender<Order>) -> Result<()> {
        let front = active_window().context("no window has focus")?;
        let is_terminal = ["windowsterminal", "cmd", "powershell", "pwsh", "conhost"]
            .contains(&front.class.as_str());
        let started = Instant::now();
        let found = selection::read(!is_terminal)?;
        let way = match &found {
            Selection::Told(_) => "told by the app",
            Selection::Copied(_) => "copied",
            Selection::Nothing => "nothing found",
            Selection::Password => "password field, not read",
        };
        println!(
            "{}: {way}, {} ms",
            front.class,
            started.elapsed().as_millis()
        );
        let Some(text) = found.text() else {
            return Ok(orders.send_blocking(Order::Close)?);
        };
        let capitals = text.to_uppercase();
        let (clicked, was_clicked) = mpsc::channel();
        let popup = show(orders, &capitals, true, clicked)?;
        let pointer = sdich_platform::windows::pointer()?;
        unsafe {
            SetWindowPos(
                popup,
                None,
                pointer.x as i32 + 12,
                pointer.y as i32 + 20,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        if was_clicked.recv_timeout(Duration::from_secs(8)).is_ok() {
            let now = active_window();
            let kept = now.as_ref() == Some(&front);
            println!("   clicked, the app kept the focus: {kept}");
            if kept && !is_terminal {
                let saved = clipboard::save()?;
                clipboard::set_passing_text(&capitals)?;
                input::paste()?;
                std::thread::sleep(Duration::from_millis(350));
                clipboard::restore(saved)?;
                println!("   pasted, the clipboard has its old content back");
            }
        }
        Ok(orders.send_blocking(Order::Close)?)
    }

    fn scenarios(folder: &Path, orders: &async_channel::Sender<Order>) -> usize {
        let mut report = Report::default();
        let page = folder.join("page.html");
        let _ = std::fs::write(&page, PAGE);
        let _ = std::fs::write(folder.join("password.html"), PASSWORD_PAGE);
        let mut apps = vec![("notepad", "notepad.exe".to_string())];
        for (name, path) in [
            (
                "chrome",
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            ),
            (
                "edge",
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            ),
            ("firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe"),
        ] {
            if Path::new(path).exists() {
                apps.push((name, path.to_string()));
            } else {
                println!("not run: {name} is not installed");
            }
        }
        for (name, path) in apps {
            println!("== {name}");
            if let Err(error) = scenario(name, &path, folder, &page, orders, &mut report) {
                report.check(name, false, format!("{error:#}"));
            }
            let _ = orders.send_blocking(Order::Close);
            if name != "notepad"
                && let Err(error) = password(name, &path, folder, &mut report)
            {
                report.check("password", false, format!("{error:#}"));
            }
        }
        println!("== by hand");
        if let Err(error) = like_the_user(folder, &page, &mut report) {
            report.check("by hand", false, format!("{error:#}"));
        }
        report.failed
    }

    /// Runs this program a second time without a folder and uses it like a person.
    fn like_the_user(folder: &Path, page: &Path, report: &mut Report) -> Result<()> {
        let log = folder.join("by-hand.txt");
        let mut program = Command::new(std::env::current_exe()?)
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(&log)?)
            .spawn()?;
        std::thread::sleep(Duration::from_secs(3));
        let result = (|| {
            let (_app, _) = start("notepad", "notepad.exe", folder, page)?;
            press_select_all();
            std::thread::sleep(Duration::from_millis(300));
            press(&[(VK_CONTROL, false), (VK_LMENU, false), (VK_D, false)]);
            std::thread::sleep(Duration::from_millis(60));
            press(&[(VK_D, true), (VK_LMENU, true), (VK_CONTROL, true)]);
            std::thread::sleep(Duration::from_secs(3));
            let pointer = sdich_platform::windows::pointer()?;
            click(pointer.x as i32 + 80, pointer.y as i32 + 60);
            std::thread::sleep(Duration::from_secs(2));
            press_select_all();
            std::thread::sleep(Duration::from_millis(300));
            selection::read(true)
        })();
        let _ = program.kill();
        println!("{}", std::fs::read_to_string(&log)?);
        let text = result?.text().unwrap_or_default();
        report.check(
            "capitals after the hotkey and a click",
            text.trim() == SELECTED.to_uppercase(),
            text,
        );
        Ok(())
    }

    /// Ends the app with all its processes.
    struct Running(Child);

    impl Drop for Running {
        fn drop(&mut self) {
            // Firefox hands its window to another process, so the window is closed as well.
            if let Some(window) = find_window(TITLE) {
                let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                std::thread::sleep(Duration::from_millis(500));
            }
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &self.0.id().to_string()])
                .output();
        }
    }

    /// Starts the app with `page` and clicks in its middle, like the user does.
    fn start(name: &str, path: &str, folder: &Path, page: &Path) -> Result<(Running, HWND)> {
        let folder = std::path::absolute(folder)?;
        let page = std::path::absolute(page)?;
        let profile = folder.join(format!("profile-{name}"));
        std::fs::create_dir_all(&profile)?;
        let mut command = Command::new(path);
        match name {
            "notepad" => {
                let file = folder.join(format!("{TITLE}.txt"));
                std::fs::write(&file, SELECTED)?;
                command.arg(file);
            }
            "firefox" => {
                std::fs::write(profile.join("user.js"), FIREFOX_PREFERENCES)?;
                command
                    .args(["-no-remote", "-profile"])
                    .arg(&profile)
                    .arg(&page);
            }
            _ => {
                command
                    .arg(format!("--user-data-dir={}", profile.display()))
                    .args(["--no-first-run", "--no-default-browser-check"])
                    .arg(format!("--app=file:///{}", page.display()));
            }
        }
        // The app of the check before may still be closing.
        wait(Duration::from_secs(10), || {
            find_window(TITLE).is_none().then_some(())
        })
        .context("the window of the last app is still open")?;
        // An app that outlives the proof must not hold its output open.
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let app = Running(command.spawn().context("the app did not start")?);
        let window = wait(Duration::from_secs(40), || find_window(TITLE))
            .context("the window of the app did not open")?;
        std::thread::sleep(Duration::from_secs(3));

        // A real click puts the app in front, like the user does.
        let area = rect(window)?;
        click((area.left + area.right) / 2, (area.top + area.bottom) / 2);
        std::thread::sleep(Duration::from_millis(700));
        Ok((app, window))
    }

    fn password(name: &str, path: &str, folder: &Path, report: &mut Report) -> Result<()> {
        let (_app, _) = start(name, path, folder, &folder.join("password.html"))?;
        let version = clipboard::version();
        let found = selection::read(true)?;
        // Firefox can need longer than sdich waits to say that it is a password.
        let passed = matches!(found, Selection::Password | Selection::Nothing)
            && clipboard::version() == version;
        report.check(
            "a password is not read or copied",
            passed,
            format!("{found:?}, clipboard {version} -> {}", clipboard::version()),
        );
        Ok(())
    }

    fn scenario(
        name: &str,
        path: &str,
        folder: &Path,
        page: &Path,
        orders: &async_channel::Sender<Order>,
        report: &mut Report,
    ) -> Result<()> {
        let is_browser = name != "notepad";
        let folder = std::path::absolute(folder)?;
        let (_app, window) = start(name, path, &folder, page)?;
        if !is_browser {
            press_select_all();
            std::thread::sleep(Duration::from_millis(300));
        }
        let front = active_window().context("no window has focus")?;
        println!("in front: {}", front.class);

        clipboard::set_text(COPIED_BEFORE)?;
        for attempt in 1..=2 {
            let started = Instant::now();
            let found = selection::read(true)?;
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
        let kept = clipboard::text()?;
        report.check(
            "clipboard after reading",
            kept.as_deref() == Some(COPIED_BEFORE),
            format!("{kept:?}"),
        );

        let blurs = || title(window).split('|').nth(3).map(str::to_string);
        let blurs_before = blurs();
        let (clicked, was_clicked) = mpsc::channel();
        let popup = show(orders, TRANSLATED, true, clicked)?;
        std::thread::sleep(Duration::from_millis(1200));
        report.check(
            "focus after opening the popup",
            active_window().as_ref() == Some(&front),
            format!("{:?}", active_window().map(|window| window.class)),
        );
        picture(&folder.join(format!("{name}-popup.png")));
        let area = rect(popup)?;
        let middle = POINT {
            x: (area.left + area.right) / 2,
            y: (area.top + area.bottom) / 2,
        };
        let on_top = unsafe { WindowFromPoint(middle) } == popup;
        report.check("popup is on top", on_top, format!("{area:?}"));
        click(middle.x, middle.y);
        let heard = was_clicked.recv_timeout(Duration::from_secs(2)).is_ok();
        report.check("popup got the click", heard, heard);
        report.check(
            "focus after the click",
            active_window().as_ref() == Some(&front),
            format!("{:?}", active_window().map(|window| window.class)),
        );
        if is_browser {
            let now = blurs();
            report.check(
                "the page never lost the focus",
                now == blurs_before,
                format!("{blurs_before:?} -> {now:?}"),
            );
        }

        let saved = clipboard::save()?;
        clipboard::set_passing_text(TRANSLATED)?;
        // The user still holds the hotkey.
        press(&[(VK_CONTROL, false), (VK_LMENU, false)]);
        input::paste()?;
        std::thread::sleep(Duration::from_millis(350));
        press(&[(VK_LMENU, true), (VK_CONTROL, true)]);
        clipboard::restore(saved)?;
        std::thread::sleep(Duration::from_millis(500));
        let kept = clipboard::text()?;
        report.check(
            "clipboard after replacing",
            kept.as_deref() == Some(COPIED_BEFORE),
            format!("{kept:?}"),
        );
        if is_browser {
            let title = title(window);
            let expected = format!("{TITLE}|Before. {TRANSLATED}. After.|0|");
            report.check("replace", title.starts_with(&expected), title);
        } else {
            press_select_all();
            std::thread::sleep(Duration::from_millis(300));
            let now = selection::read(true)?;
            let passed = matches!(&now, Selection::Told(text) | Selection::Copied(text) if text.trim() == TRANSLATED);
            report.check("replace", passed, format!("{now:?}"));
        }

        // Without the fix the same click must take the focus, or the checks above prove nothing.
        let (clicked, _keep) = mpsc::channel();
        let popup = show(orders, TRANSLATED, false, clicked)?;
        std::thread::sleep(Duration::from_millis(800));
        let area = rect(popup)?;
        click((area.left + area.right) / 2, (area.top + area.bottom) / 2);
        std::thread::sleep(Duration::from_millis(500));
        let now = active_window();
        report.check(
            "control: a plain popup takes the focus",
            now.as_ref() != Some(&front),
            format!("{:?}", now.map(|window| window.class)),
        );
        Ok(())
    }

    fn show(
        orders: &async_channel::Sender<Order>,
        text: &str,
        inactive: bool,
        clicked: mpsc::Sender<()>,
    ) -> Result<HWND> {
        let (opened, is_open) = mpsc::channel();
        orders.send_blocking(Order::Open(Open {
            text: text.to_string().into(),
            inactive,
            clicked,
            opened,
        }))?;
        let id = is_open
            .recv_timeout(Duration::from_secs(20))
            .context("the popup did not open")??;
        Ok(HWND(id as *mut _))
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

    fn title(window: HWND) -> String {
        let mut text = [0u16; 512];
        let length = unsafe { GetWindowTextW(window, &mut text) };
        String::from_utf16_lossy(&text[..length as usize])
    }

    fn find_window(start: &str) -> Option<HWND> {
        unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
            unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
            true.into()
        }
        let mut windows: Vec<HWND> = Vec::new();
        unsafe { EnumWindows(Some(add), LPARAM(&raw mut windows as isize)) }.ok()?;
        windows.into_iter().find(|window| {
            unsafe { IsWindowVisible(*window) }.as_bool() && title(*window).starts_with(start)
        })
    }

    fn rect(window: HWND) -> Result<RECT> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(window, &mut rect)? };
        Ok(rect)
    }

    fn click(x: i32, y: i32) {
        let mouse = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let size = std::mem::size_of::<INPUT>() as i32;
        unsafe {
            let _ = SetCursorPos(x, y);
            std::thread::sleep(Duration::from_millis(80));
            SendInput(&[mouse(MOUSEEVENTF_LEFTDOWN)], size);
            std::thread::sleep(Duration::from_millis(40));
            SendInput(&[mouse(MOUSEEVENTF_LEFTUP)], size);
        }
    }

    /// Each key goes down, or up for `true`.
    fn press(keys: &[(VIRTUAL_KEY, bool)]) {
        let keys: Vec<_> = keys
            .iter()
            .map(|(key, up)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: *key,
                        dwFlags: if *up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        ..Default::default()
                    },
                },
            })
            .collect();
        unsafe { SendInput(&keys, std::mem::size_of::<INPUT>() as i32) };
    }

    fn press_select_all() {
        press(&[
            (VK_CONTROL, false),
            (VK_A, false),
            (VK_A, true),
            (VK_CONTROL, true),
        ]);
    }

    fn picture(file: &Path) {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
             $a=[Windows.Forms.Screen]::PrimaryScreen.Bounds; \
             $b=New-Object Drawing.Bitmap $a.Width,$a.Height; \
             [Drawing.Graphics]::FromImage($b).CopyFromScreen(0,0,0,0,$b.Size); $b.Save('{}')",
            file.display()
        );
        use std::os::windows::process::CommandExt as _;
        const NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(NO_WINDOW)
            .output();
    }
}
