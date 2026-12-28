"""Uses the real sdich on a real Windows desktop: python tests/windows/app.py PROGRAMS RESULTS

It drags over text, clicks and types like a person, so leave the mouse alone meanwhile. PROGRAMS is
the folder with sdich.exe and sdich-daemon.exe. Pictures go to RESULTS. Needs Pillow.
"""

import ctypes
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes

from PIL import ImageDraw, ImageGrab

user32 = ctypes.windll.user32
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
user32.GetForegroundWindow.restype = wintypes.HWND
user32.FindWindowW.restype = wintypes.HWND
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND] + [ctypes.c_int] * 4 + [wintypes.UINT]

programs = pathlib.Path(sys.argv[1]).resolve()
results = pathlib.Path(sys.argv[2]).resolve()
results.mkdir(parents=True, exist_ok=True)
work = pathlib.Path(tempfile.mkdtemp())
root = pathlib.Path(__file__).resolve().parents[2]
PORT = 28761
TEXT = "The best tools disappear."
TRANSLATED = f"[dịch] {TEXT}"
CTRL, ALT, SHIFT = 0x11, 0x12, 0x10
TITLE = "sdich-test"
PAGE = """<!doctype html><meta charset="utf-8"><title>sdich-test</title>
<body style="margin:0"><textarea id="t" spellcheck="false"
 style="box-sizing:border-box;width:100vw;height:100vh;font:24px sans-serif;border:0;padding:40px"></textarea>
<script>
const t = document.getElementById("t"); let enters = 0, blurs = 0;
const show = () => document.title = `sdich-test|${t.value}|${enters}|${blurs}|`;
t.value = "TEXT"; t.oninput = show;
t.onkeydown = e => { if (e.key === "Enter") enters++; show(); };
window.onblur = () => { blurs++; show(); };
show();
</script>""".replace("TEXT", TEXT)

failed = []


def check(name, passed, detail=""):
    print(f"{'ok' if passed else 'FAIL'}: {name}{f': {detail}' if detail != '' else ''}", flush=True)
    if not passed:
        failed.append(name)


def until(seconds, look):
    end = time.time() + seconds
    while True:
        found = look()
        if found or time.time() > end:
            return found
        time.sleep(0.05)


def title(window):
    text = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(window, text, 512)
    return text.value


def find(start):
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def look(window, _):
        if user32.IsWindowVisible(window) and title(window).startswith(start):
            found.append(window)
        return True

    user32.EnumWindows(look, 0)
    return found[0] if found else None


def surface(name):
    """A small window of sdich."""
    return find(name)


def area(window):
    rect = wintypes.RECT()
    user32.GetWindowRect(window, ctypes.byref(rect))
    return rect.left, rect.top, rect.right, rect.bottom


def move(x, y):
    # As from a mouse, because Windows hides the pointer when only a program sets its place.
    width, height = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
    user32.mouse_event(0x8001, round(x * 65536 / width + 0.5), round(y * 65536 / height + 0.5), 0, 0)
    time.sleep(0.03)


def click(x, y):
    move(x, y)
    time.sleep(0.1)
    user32.mouse_event(2, 0, 0, 0, 0)
    time.sleep(0.05)
    user32.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.1)


def click_in(window, x, y):
    """A negative position counts from the right or the bottom."""
    left, top, right, bottom = area(window)
    click((left if x >= 0 else right) + x, (top if y >= 0 else bottom) + y)


def drag(start, end):
    move(*start)
    time.sleep(0.2)
    user32.mouse_event(2, 0, 0, 0, 0)
    for part in range(1, 11):
        move(*(a + (b - a) * part / 10 for a, b in zip(start, end)))
    shape = pointer_shape()
    user32.mouse_event(4, 0, 0, 0, 0)
    return shape


class Pointer(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("flags", wintypes.DWORD), ("shape", ctypes.c_void_p), ("at", wintypes.POINT)]


user32.LoadCursorW.restype = ctypes.c_void_p
user32.LoadCursorW.argtypes = [ctypes.c_void_p, ctypes.c_void_p]


def pointer_shape():
    pointer = Pointer(size=ctypes.sizeof(Pointer))
    user32.GetCursorInfo(ctypes.byref(pointer))
    return "text" if pointer.shape == user32.LoadCursorW(None, 32513) else f"other {pointer.shape} {pointer.flags}"


def press(*keys):
    for key in keys:
        user32.keybd_event(key, 0, 0, 0)
    time.sleep(0.06)
    for key in reversed(keys):
        user32.keybd_event(key, 0, 2, 0)


def type_text(text):
    for letter in text:
        code = user32.VkKeyScanW(ord(letter))
        press(*([SHIFT] if code & 0x100 else []), code & 0xFF)


def picture(name, *windows, around=24):
    """The windows with a bit of what is around them, or the whole screen."""
    time.sleep(0.5)
    box = None
    if windows:
        areas = [area(window) for window in windows]
        box = (
            max(0, min(a[0] for a in areas) - around),
            max(0, min(a[1] for a in areas) - around),
            max(a[2] for a in areas) + around,
            max(a[3] for a in areas) + around,
        )
    ImageGrab.grab(box).save(results / f"{name}.png")


environment = {
    **os.environ,
    "SDICH_CONFIG_DIR": str(work / "config"),
    "SDICH_STATE_DIR": str(work / "state"),
    "SDICH_SOCKET": str(work / "sdich.sock"),
    "SDICH_KEYRING": "off",
}


def sdich(*words):
    command = [programs / "sdich.exe", *words]
    pipe = subprocess.PIPE
    process = subprocess.Popen(command, env=environment, stdout=pipe, stderr=pipe, encoding="utf-8")
    try:
        output, errors = process.communicate(timeout=30)
    except subprocess.TimeoutExpired:
        # A daemon that holds the pipe would keep this waiting forever.
        subprocess.run(["taskkill", "/F", "/IM", "sdich-daemon.exe"], capture_output=True)
        process.kill()
        raise
    if process.returncode:
        raise RuntimeError(f"sdich {words}: {errors}")
    return output


def status():
    return json.loads(sdich("status", "--json"))


def popup_is(field, value):
    return ((status()["popup"] or {}).get(field)) == value


def clipboard(text=None):
    script = "Get-Clipboard -Raw" if text is None else f"Set-Clipboard '{text}'"
    script = f"[Console]::OutputEncoding=[Text.Encoding]::UTF8; {script}"
    done = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, encoding="utf-8")
    return done.stdout.strip()


def settings(**values):
    lines = {"language": '"vi"', "appearance": '"dark"', "chain": '["custom"]', **values}
    text = "".join(f"{name} = {value}\n" for name, value in lines.items())
    text += f'[providers.custom]\nbase_url = "http://127.0.0.1:{PORT}"\nmodel = "mock"\n'
    (work / "config").mkdir(exist_ok=True)
    (work / "config" / "config.toml").write_text(text, encoding="utf-8")


class App:
    """A browser or Notepad with the text, in front, with the size a person would give it."""

    def __init__(self, name, path, profile=""):
        self.name = name
        profile = work / f"profile-{name}{profile}"
        profile.mkdir()
        page = work / "page.html"
        page.write_text(PAGE, encoding="utf-8")
        if name == "notepad":
            file = work / f"{TITLE}.txt"
            file.write_text(TEXT)
            command = [path, file]
        elif name == "firefox":
            shutil.copy(root / "tests" / "windows" / "firefox.js", profile / "user.js")
            command = [path, "-no-remote", "-profile", profile, page]
        else:
            command = [path, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check"]
            command.append(f"--app=file:///{page.as_posix()}")
        self.process = subprocess.Popen(
            command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        self.window = until(40, lambda: find(TITLE))
        if not self.window:
            raise RuntimeError(f"{name} did not open")
        time.sleep(3)
        user32.SetWindowPos(self.window, None, 60, 40, 860, 620, 4)
        time.sleep(1)
        left, top, right, bottom = area(self.window)
        click((left + right) / 2, bottom - 120)
        time.sleep(0.7)

    def select(self):
        """Drags over the line of text, from behind its end to before its start."""
        left, top, _, _ = area(self.window)
        # Where the first line is: below the title, the menu or the address bar.
        y = top + {"notepad": 90, "firefox": 140}.get(self.name, 86)
        return drag((left + 560, y), (left + (12 if self.name == "notepad" else 30), y))

    def text(self):
        return (title(self.window).split("|") + [""])[1]

    def close(self):
        user32.PostMessageW(self.window, 0x10, 0, 0)
        time.sleep(1)
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(self.process.pid)], capture_output=True)
        until(10, lambda: not find(TITLE))


def in_front():
    return user32.GetForegroundWindow()


def in_browser(name, path):
    print(f"== {name}")
    app = App(name, path)
    try:
        clipboard("copied before")
        check(f"{name}: the app is in front", in_front() == app.window, title(in_front()))
        print(f"pointer over the text: {app.select()}")
        icon = until(5, lambda: surface("sdich-icon"))
        if not check_there(f"{name}: icons beside the selection", icon):
            picture(f"{name}-no-icon")
            return
        picture(f"{name}-icons", icon, around=130)
        picture(f"{name}-screen")
        left, top, right, bottom = area(icon)
        check(f"{name}: the icons have their size", (right - left, bottom - top) == (60, 28), area(icon))
        move(left + 12, top + 12)
        move(left + 14, top + 14)
        tip = until(3, lambda: surface("sdich-tip"))
        check_there(f"{name}: the icon tells its name", tip)
        if tip:
            picture(f"{name}-tip", icon, tip, around=60)
        click(left + 14, top + 14)
        done = until(8, lambda: popup_is("phase", "done"))
        popup = surface("sdich-popup")
        if not check_there(f"{name}: a click opens the popup", done and popup):
            print(json.dumps(status(), ensure_ascii=False))
            picture(f"{name}-no-popup")
            return
        check(f"{name}: the right text", popup_is("source", TEXT), status()["popup"]["source"])
        check(f"{name}: the app kept the focus", in_front() == app.window, title(in_front()))
        picture(f"{name}-popup", popup)
        picture(f"{name}-popup-screen")
        click_in(popup, 110, -26)
        replaced = until(5, lambda: app.text() == TRANSLATED)
        check(f"{name}: Replace changes the text", replaced, title(app.window))
        check(f"{name}: no Enter, and the page never lost the focus", "|0|0|" in title(app.window))
        check(f"{name}: the popup says so", until(3, lambda: popup_is("replaced", True)))
        picture(f"{name}-replaced", popup)
        gone = until(8, lambda: move(20, 20) or not surface("sdich-popup"))
        check(f"{name}: the popup goes away", gone)
        check(f"{name}: the clipboard has its old content", clipboard() == "copied before", clipboard())
    finally:
        sdich("close")
        app.close()


def check_there(name, found):
    check(name, bool(found))
    return bool(found)


def in_notepad():
    print("== notepad, with the hotkeys")
    app = App("notepad", "notepad.exe")
    try:
        press(CTRL, ord("A"))
        time.sleep(0.4)
        press(CTRL, ALT, ord("D"))
        done = until(8, lambda: popup_is("phase", "done"))
        popup = surface("sdich-popup")
        if not check_there("Ctrl+Alt+D opens the popup", done and popup):
            picture("notepad-no-popup")
            return
        check("the right text", popup_is("source", TEXT), status()["popup"]["source"])
        check("the app kept the focus", in_front() == app.window, title(in_front()))
        picture("notepad-popup", popup)
        click_in(popup, 90, 24)
        check("the languages open", until(2, lambda: popup_is("languages", True)))
        picture("languages", popup)
        click_in(popup, 90, 24)
        click_in(popup, 34, -26)
        check("Copy fills the clipboard", until(5, lambda: clipboard() == TRANSLATED), clipboard())
        click_in(popup, -46, 24)
        check("the popup can be pinned", until(2, lambda: popup_is("pinned", True)))
        picture("pinned", popup)
        left, top, _, _ = area(app.window)
        click(left + 600, top + 500)
        time.sleep(0.5)
        check("a pinned popup stays after a click outside", surface("sdich-popup"))
        click_in(popup, -46, 24)
        until(2, lambda: popup_is("pinned", False))
        click(left + 600, top + 500)
        check("a click outside closes it", until(3, lambda: not surface("sdich-popup")))
        press(CTRL, ord("A"))
        time.sleep(0.4)
        press(CTRL, ALT, ord("R"))
        check("Ctrl+Alt+R replaces", until(8, lambda: popup_is("replaced", True)), status()["popup"])
        sdich("close")
    finally:
        app.close()


def in_window():
    print("== the window of sdich")
    press(CTRL, ALT, ord("T"))
    window = until(8, lambda: user32.FindWindowW(None, "sdich"))
    if not check_there("Ctrl+Alt+T opens the window", window):
        picture("no-window")
        return
    check("it is in front", until(3, lambda: in_front() == window), title(in_front()))
    user32.SetWindowPos(window, None, 80, 60, 0, 0, 5)
    time.sleep(0.5)
    if in_front() != window:
        click_in(window, 300, 10)
    type_text("Good tools stay out of the way.")
    wanted = "[dịch] Good tools stay out of the way."
    check("typed text is translated", until(8, lambda: status()["window"]["text"] == wanted), status()["window"]["text"])
    picture("window", window, around=0)
    sdich("providers")
    time.sleep(1)
    picture("providers", window, around=0)
    sdich("settings")
    origin = client(window)
    for at, page in enumerate(["general", "translation", "smart", "hotkeys", "appearance", "about"]):
        # The places from tests/e2e: the first page is at 75, the next one 39 lower.
        for y in (75 + 39 * at, 64 + 36 * at):
            click(origin[0] + 60, origin[1] + y)
            if until(1, lambda: status()["window"]["settings"]["page"] == page):
                break
        found = status()["window"]["settings"]["page"]
        check(f"the page {page}", found == page, found)
        picture(f"settings-{page}", window, around=0)
    user32.PostMessageW(window, 0x10, 0, 0)
    check("the window closes", until(3, lambda: not user32.FindWindowW(None, "sdich")))
    check("sdich still runs", status()["pid"])


def client(window):
    corner = wintypes.POINT()
    user32.ClientToScreen(wintypes.HWND(window), ctypes.byref(corner))
    return corner.x, corner.y


def seconds_used(pid):
    kernel32 = ctypes.windll.kernel32
    kernel32.OpenProcess.restype = wintypes.HANDLE
    process = wintypes.HANDLE(kernel32.OpenProcess(0x1000, False, pid))
    times = [wintypes.FILETIME() for _ in range(4)]
    kernel32.GetProcessTimes(process, *(ctypes.byref(one) for one in times))
    kernel32.CloseHandle(process)
    return sum((one.dwHighDateTime << 32) + one.dwLowDateTime for one in times[2:]) / 1e7


def lifecycle():
    print("== start, idle, quit")
    pid = status()["pid"]
    move(500, 300)
    time.sleep(2)
    before = seconds_used(pid)
    time.sleep(8)
    used = seconds_used(pid) - before
    check("no measurable work while idle for 8 s", used <= 0.02, f"{used:.3f} s of CPU")
    picture("taskbar")
    again = subprocess.run([programs / "sdich-daemon.exe"], env=environment, timeout=20)
    check("a second start ends", again.returncode == 0, again.returncode)
    window = until(5, lambda: user32.FindWindowW(None, "sdich"))
    check("and shows the window of the first", window and status()["pid"] == pid)
    sdich("quit")
    settings(appearance='"light"', language='"en"')
    check("quit ends it", until(5, lambda: not running(pid)))
    sdich("start")
    sdich("settings")
    window = until(5, lambda: user32.FindWindowW(None, "sdich"))
    picture("light", window, around=0)


def running(pid):
    listed = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/NH"], capture_output=True, text=True).stdout
    return "sdich" in listed


class Film:
    """Keeps pictures of the screen while the block runs, with the pointer drawn in."""

    def __enter__(self):
        self.pictures, self.runs = [], True
        self.thread = threading.Thread(target=self.take)
        self.thread.start()
        return self

    def take(self):
        start = time.time()
        while self.runs:
            picture = ImageGrab.grab((0, 0, 1000, 720))
            at = wintypes.POINT()
            user32.GetCursorPos(ctypes.byref(at))
            arrow = [(0, 0), (0, 17), (4, 13), (7, 20), (10, 19), (7, 12), (12, 12)]
            ImageDraw.Draw(picture).polygon([(at.x + x, at.y + y) for x, y in arrow], "white", "black")
            self.pictures.append((time.time() - start, picture))
            time.sleep(0.03)

    def __exit__(self, *_):
        self.runs = False
        self.thread.join()
        folder = results / "film"
        folder.mkdir()
        lines = []
        times = [at for at, _ in self.pictures]
        for number, (at, picture) in enumerate(self.pictures):
            picture.save(folder / f"{number:04}.png")
            shown = (times[number + 1] if number + 1 < len(times) else at + 1) - at
            lines.append(f"file '{number:04}.png'\nduration {shown:.3f}\n")
        (folder / "list.txt").write_text("".join(lines))


def slow_app():
    """The clipboard of the user survives an app that copies too late for sdich."""
    print("== an app that copies late")
    for mode in ["late", "never"]:
        folder = work / f"late-{mode}"
        folder.mkdir()
        (folder / "mode").write_text(mode)
        copied = lambda: (folder / "copied").read_text().split("\n")[:-1] if (folder / "copied").exists() else []
        process = subprocess.Popen([sys.executable, root / "tests" / "windows" / "late.py", folder])
        try:
            window = until(20, lambda: find("sdich-late"))
            time.sleep(1)
            click_in(window, 250, 150)
            check(f"{mode}: the app is in front", in_front() == window, title(in_front()))
            clipboard("copied before")
            press(CTRL, ALT, ord("D"))
            if mode == "late":
                check("late: the app copies", until(12, copied) == ["selected in the slow app"], copied())
                kept = until(4, lambda: clipboard() == "copied before")
                check("late: the clipboard has its old content", kept, clipboard())
            else:
                # sdich has given up by now, and still watches the clipboard.
                time.sleep(4)
                check("never: nothing was copied", copied() == [] and clipboard() == "copied before", clipboard())
                press(CTRL, ord("C"))
                check("never: the user copies", until(5, copied) == ["copied by the user"], copied())
                time.sleep(2)
                check("never: what the user copied stays", clipboard() == "copied by the user", clipboard())
        finally:
            sdich("close")
            process.kill()
            until(5, lambda: not find("sdich-late"))


def with_google():
    """The settings of a new user: no key, and Google translates."""
    print("== Google, without a key")
    sdich("quit")
    (work / "config" / "config.toml").write_text('language = "vi"\nappearance = "dark"\n', encoding="utf-8")
    sdich("start")
    console = find("C:\\ProgramData")
    if console:
        user32.ShowWindow(wintypes.HWND(console), 6)
    app = App("chrome", BROWSERS["chrome"], "google")
    try:
        with Film():
            time.sleep(0.8)
            app.select()
            icon = until(5, lambda: surface("sdich-icon"))
            time.sleep(1)
            left, top, _, _ = area(icon)
            glide(left + 14, top + 14)
            time.sleep(1)
            click(left + 14, top + 14)
            done = until(15, lambda: popup_is("phase", "done"))
            check("Google translates", done and popup_is("provider", "google"), status()["popup"])
            time.sleep(2)
            left, _, _, bottom = area(surface("sdich-popup"))
            glide(left + 110, bottom - 26)
            time.sleep(0.5)
            click(left + 110, bottom - 26)
            check("and the text is replaced", until(5, lambda: app.text() not in ("", TEXT)), app.text())
            time.sleep(2.5)
    finally:
        sdich("close")
        app.close()


def glide(x, y):
    at = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(at))
    for part in range(1, 21):
        move(at.x + (x - at.x) * part / 20, at.y + (y - at.y) * part / 20)


BROWSERS = {
    "chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    "edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    "firefox": r"C:\Program Files\Mozilla Firefox\firefox.exe",
}


class MouseKeys(ctypes.Structure):
    _fields_ = [(name, wintypes.DWORD) for name in ["size", "flags", "speed", "time", "ctrl", "a", "b"]]


def show_pointer():
    """A machine without a mouse has no pointer, and then no app can say what is under it. Moving the
    pointer with the number keys brings it back."""
    keys = MouseKeys(size=ctypes.sizeof(MouseKeys), flags=3, speed=40, time=3000)
    user32.SystemParametersInfoW(0x37, keys.size, ctypes.byref(keys), 0)


def main():
    show_pointer()
    settings()
    mock = subprocess.Popen([sys.executable, root / "tests" / "e2e" / "mock.py", str(PORT), str(work)])
    try:
        sdich("start")
        check("sdich starts", status()["pid"])
        parts = [lambda name=name, path=path: in_browser(name, path) for name, path in BROWSERS.items()]
        for part in [*parts, in_notepad, slow_app, in_window, lifecycle, with_google]:
            try:
                part()
            except Exception as error:  # The other parts still tell something.
                check(getattr(part, "__name__", "part"), False, repr(error))
                picture(f"error-{len(failed)}")
    finally:
        try:
            sdich("quit")
        except Exception:
            pass
        mock.kill()
    print(f"{len(failed)} checks failed" if failed else "all checks passed")
    return 1 if failed else 0


sys.exit(main())
