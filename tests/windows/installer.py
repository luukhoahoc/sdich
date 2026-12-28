"""Installs, updates and removes sdich on a Windows that never had it: python tests/windows/installer.py DIST RESULTS

It works in the real user profile, so run it on a machine for tests only. DIST is the folder with the
installer and the zip. Pictures go to RESULTS. Needs Pillow.
"""

import ctypes
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import winreg
import zipfile
from ctypes import wintypes

from PIL import ImageGrab

user32 = ctypes.windll.user32
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
user32.FindWindowW.restype = wintypes.HWND
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.IsWindowVisible.argtypes = [wintypes.HWND]

dist = pathlib.Path(sys.argv[1]).resolve()
results = pathlib.Path(sys.argv[2]).resolve()
results.mkdir(parents=True, exist_ok=True)
setup = dist / "sdich-windows-x86_64-setup.exe"
app = pathlib.Path(os.environ["LOCALAPPDATA"], "Programs", "sdich")
shortcut = pathlib.Path(os.environ["APPDATA"], "Microsoft/Windows/Start Menu/Programs/sdich.lnk")
settings = pathlib.Path(os.environ["APPDATA"], "sdich", "config.toml")
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
NAME = r"Software\Classes\AppUserModelId\io.github.luukhoahoc.sdich"
UNINSTALL = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.luukhoahoc.sdich_is1"
QUIET = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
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
        time.sleep(0.1)


def picture(name, window):
    area = wintypes.RECT()
    user32.GetWindowRect(window, ctypes.byref(area))
    ImageGrab.grab((area.left, area.top, area.right, area.bottom)).save(results / f"{name}.png")


def page():
    """The window of the installer. It is made anew while the installer starts."""
    window = user32.FindWindowW("TWizardForm", None)
    area = wintypes.RECT()
    user32.GetWindowRect(window, ctypes.byref(area))
    return window if user32.IsWindowVisible(window) and area.right > area.left else None


def value(key, name):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as opened:
            return winreg.QueryValueEx(opened, name)[0]
    except FileNotFoundError:
        return None


def runs():
    listing = subprocess.run(["tasklist", "/FI", "IMAGENAME eq sdich-daemon.exe"], capture_output=True, text=True)
    return "sdich-daemon" in listing.stdout


def sdich(*words):
    done = subprocess.run([app / "sdich.exe", *words], capture_output=True, text=True, encoding="utf-8", timeout=60)
    return done.stdout.strip() or done.stderr.strip()


def press_enter(window):
    user32.SetForegroundWindow(window)
    time.sleep(0.2)
    user32.keybd_event(0x0D, 0, 0, 0)
    user32.keybd_event(0x0D, 0, 2, 0)


def by_hand():
    print("== install by hand")
    installer = subprocess.Popen([setup, "/LANG=vi"])
    check("the installer opens without asking for an administrator", until(30, page))
    time.sleep(2)
    picture("1-welcome", page())
    press_enter(page())
    time.sleep(1)
    picture("2-folder", page())
    press_enter(page())
    until(60, lambda: value(UNINSTALL, "DisplayVersion"))
    time.sleep(2)
    picture("3-done", page())
    press_enter(page())
    check("it ends", installer.wait(60) == 0, installer.returncode)
    window = until(20, lambda: user32.FindWindowW(None, "sdich"))
    check("and opens sdich", window)
    time.sleep(2)
    if window:
        picture("4-sdich", window)
    check("the programs are there", (app / "sdich-daemon.exe").exists(), sorted(p.name for p in app.iterdir()))
    check("the Start menu has sdich", shortcut.exists())
    check("Windows lists it", value(UNINSTALL, "DisplayVersion"), value(UNINSTALL, "DisplayVersion"))
    answer = sdich("translate", "--to", "vi", "Good morning")
    check("it translates", "buổi sáng" in answer.lower(), answer)


def keys():
    print("== a key in the Credential Manager")
    secret = "sdich-test-FAKEKEY"
    stored = subprocess.run(
        [app / "sdich.exe", "providers", "add", "mistral", "--json"], input=secret, capture_output=True, text=True
    )
    check("a key is stored", stored.returncode == 0, stored.stdout.strip() or stored.stderr.strip())

    def listed():
        return "mistral" in subprocess.run(["cmdkey", "/list"], capture_output=True, text=True).stdout

    check("Windows has it", listed())
    sdich("quit")
    until(10, lambda: not runs())
    sdich("start")
    providers = json.loads(sdich("providers", "list", "--json"))["providers"]
    pool = next(p for p in providers if p["id"] == "mistral")["keys"]
    check("it is there after a restart", len(pool) == 1, pool)
    # A running sdich keeps its lock file to itself, and nobody else can read that.
    sdich("quit")
    until(10, lambda: not runs())
    folders = [settings.parent, pathlib.Path(os.environ["LOCALAPPDATA"], "sdich")]
    # The socket stays after sdich ended. It has no content, and Windows does not open it as a file.
    files = [
        f
        for folder in folders
        if folder.exists()
        for f in folder.rglob("*")
        if f.suffix != ".sock" and f.is_file()
    ]

    def holds(file):
        try:
            return secret.encode() in file.read_bytes()
        except OSError as error:
            raise RuntimeError(f"cannot read {file}: {error}") from error

    leaks = [f.name for f in files if holds(f)]
    check("no file holds it", files and not leaks, leaks or [f.name for f in files])
    sdich("start")
    sdich("providers", "remove", "mistral", pool[0]["id"])
    check("it is deleted again", not listed())


def update():
    print("== install again while it runs")
    (app / "LICENSE.txt").write_text("old")
    check("sdich runs before", runs())
    done = subprocess.run([setup, *QUIET], timeout=120)
    check("the update succeeds", done.returncode == 0, done.returncode)
    check("the files are new", (app / "LICENSE.txt").read_text(encoding="utf-8").startswith("MIT License"))
    check("the old sdich ended", not runs())


def remove():
    print("== remove while it runs")
    sdich("start")
    # As the switch in the settings and a first notification do.
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, RUN) as key:
        winreg.SetValueEx(key, "sdich", 0, winreg.REG_SZ, "test")
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, NAME) as key:
        winreg.SetValueEx(key, "DisplayName", 0, winreg.REG_SZ, "sdich")
    settings.parent.mkdir(exist_ok=True)
    if not settings.exists():
        settings.write_text('language = "vi"\n')
    check("sdich runs before", runs())
    subprocess.run([app / "unins000.exe", *QUIET], timeout=120)
    check("its folder is gone", until(20, lambda: not app.exists()), list(app.iterdir()) if app.exists() else "")
    check("sdich ended", not runs())
    check("the Start menu is clean", not shortcut.exists())
    check("Windows no longer starts it", value(RUN, "sdich") is None)
    check("nor lists it", value(UNINSTALL, "DisplayVersion") is None)
    check("the name for notifications is gone", value(NAME, "DisplayName") is None)
    check("the settings of the user stay", settings.exists())


def portable():
    print("== the zip")
    folder = pathlib.Path(tempfile.mkdtemp())
    zipfile.ZipFile(dist / "sdich-windows-x86_64.zip").extractall(folder)
    program = folder / "sdich-windows-x86_64" / "sdich.exe"
    done = subprocess.run([program, "--version"], capture_output=True, text=True)
    check("it holds a working sdich", done.stdout.startswith("sdich "), done.stdout.strip())


for part in [by_hand, keys, update, remove, portable]:
    try:
        part()
    except Exception as error:
        check(part.__name__, False, repr(error))
        ImageGrab.grab().save(results / f"error-{part.__name__}.png")
print(f"{len(failed)} checks failed" if failed else "all checks passed")
sys.exit(bool(failed))
