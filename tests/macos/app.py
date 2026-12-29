"""Uses the real sdich.app on a real Mac: python3 tests/macos/app.py APP RESULTS

It drags over text, clicks and presses keys like a person, so leave the mouse alone meanwhile. APP is
sdich.app and RESULTS gets the pictures. The program that runs this needs the Accessibility and the
screen recording permission, as on the runners of GitHub.
"""

import ctypes
import http.server
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time

from restart import RestartFailure, run_restart_cycles, wait_for_daemon

app = pathlib.Path(sys.argv[1]).resolve()
results = pathlib.Path(sys.argv[2]).resolve()
results.mkdir(parents=True, exist_ok=True)
work = pathlib.Path(tempfile.mkdtemp())
root = pathlib.Path(__file__).resolve().parents[2]
PORT, PAGES = 28761, 28762
TEXT = "The best tools disappear."
TRANSLATED = f"[dịch] {TEXT}"
KEYS = {"A": 0, "C": 8, "D": 2, "R": 15, "control": 59, "option": 58, "command": 55}
FLAGS = {"control": 0x40000, "option": 0x80000, "command": 0x100000}
BROWSERS = {"safari": "Safari", "chrome": "Google Chrome"}

PAGE = """<!doctype html><meta charset="utf-8"><title>sdich-test</title>
<body style="margin:0"><textarea id="t" spellcheck="false" style="box-sizing:border-box;width:100vw;
height:100vh;font:24px/32px monospace;border:0;padding:40px;resize:none"></textarea><script>
const t = document.getElementById("t"), text = "SAMPLE"; let blurs = 0, enters = 0;
t.value = text;
const draw = document.createElement("canvas").getContext("2d"); draw.font = "24px monospace";
const fixture = new URLSearchParams(location.search).get("fixture") || "";
const report = () => {
  const left = screenX + (outerWidth - innerWidth) / 2 + 40, top = screenY + outerHeight - innerHeight + 56;
  fetch("/report?fixture=" + encodeURIComponent(fixture), {method: "POST", body: JSON.stringify({value: t.value, blurs, enters, left, top,
    right: left + draw.measureText(text).width, focused: document.hasFocus(),
    selected: t.value.slice(t.selectionStart, t.selectionEnd)})});
};
window.onblur = () => { blurs++; report(); };
t.onkeydown = e => { if (e.key === "Enter") enters++; };
setInterval(report, 200);
</script>""".replace("SAMPLE", TEXT)
PASSWORD = """<!doctype html><meta charset="utf-8"><title>sdich-test</title>
<body style="margin:0"><input id="t" type="password" value="not-a-real-password"
style="width:100vw;height:100vh;font-size:24px"><script>
const t = document.getElementById("t"), fixture = new URLSearchParams(location.search).get("fixture") || "";
setInterval(() => fetch("/report?fixture=" + encodeURIComponent(fixture), {method: "POST", body: JSON.stringify({password: true,
  focused: document.hasFocus(), left: screenX + 200, top: screenY + outerHeight - innerHeight + 200})}), 200);
t.onmouseup = () => setTimeout(() => t.select(), 0);
</script>"""

report = {}
failed = []
readiness_failed = False
active_fixture = ""



class Pages(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = (PASSWORD if self.path.startswith("/password") else PAGE).encode()
        self.send_response(200)
        self.send_header("content-type", "text/html; charset=utf-8")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        from urllib.parse import parse_qs, urlsplit
        fixture = parse_qs(urlsplit(self.path).query).get("fixture", [""])[0]
        state = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if fixture == active_fixture:
            report.clear()
            report.update(state)
            report["fixture"] = fixture
        self.send_response(204)
        self.end_headers()

    def log_message(self, *_):
        pass


def check(name, passed, detail=""):
    print(f"{'ok' if passed else 'FAIL'}: {name}{f': {detail}' if detail != '' else ''}", flush=True)
    if not passed:
        failed.append(name)
    return bool(passed)


def until(seconds, look):
    end = time.time() + seconds
    while True:
        found = look()
        if found or time.time() > end:
            return found
        time.sleep(0.1)


class Point(ctypes.Structure):
    _fields_ = [("x", ctypes.c_double), ("y", ctypes.c_double)]


graphics = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
graphics.CGEventCreateMouseEvent.restype = ctypes.c_void_p
graphics.CGEventCreateMouseEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint32, Point, ctypes.c_uint32]
graphics.CGEventCreateKeyboardEvent.restype = ctypes.c_void_p
graphics.CGEventCreateKeyboardEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint16, ctypes.c_bool]
graphics.CGEventSetFlags.argtypes = [ctypes.c_void_p, ctypes.c_uint64]
graphics.CGEventSetIntegerValueField.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int64]
graphics.CGEventPost.argtypes = [ctypes.c_uint32, ctypes.c_void_p]
MOVED, DOWN, UP, DRAGGED = 5, 1, 2, 6


def mouse(kind, x, y):
    event = graphics.CGEventCreateMouseEvent(None, kind, Point(x, y), 0)
    graphics.CGEventSetFlags(event, 0)
    if kind != MOVED:
        graphics.CGEventSetIntegerValueField(event, 1, 1)
    graphics.CGEventPost(0, event)
    time.sleep(0.03)


def click(x, y):
    mouse(MOVED, x, y)
    time.sleep(0.15)
    mouse(DOWN, x, y)
    time.sleep(0.05)
    mouse(UP, x, y)
    time.sleep(0.15)


def drag(start, end, y):
    mouse(MOVED, start, y)
    time.sleep(0.3)
    mouse(DOWN, start, y)
    for part in range(1, 11):
        mouse(DRAGGED, start + (end - start) * part / 10, y)
    mouse(UP, end, y)


def key(code, down, flags):
    event = graphics.CGEventCreateKeyboardEvent(None, code, down)
    graphics.CGEventSetFlags(event, flags)
    graphics.CGEventPost(0, event)
    time.sleep(0.03)


def press(letter, *modifiers):
    flags = 0
    for modifier in modifiers:
        flags |= FLAGS[modifier]
        key(KEYS[modifier], True, flags)
    key(KEYS[letter], True, flags)
    time.sleep(0.05)
    key(KEYS[letter], False, flags)
    for modifier in modifiers:
        flags &= ~FLAGS[modifier]
        key(KEYS[modifier], False, flags)


def picture(name):
    time.sleep(0.6)
    subprocess.run(["screencapture", "-x", results / f"{name}.png"])


def clipboard(text=None):
    if text is None:
        return subprocess.run(["pbpaste"], capture_output=True, encoding="utf-8").stdout
    subprocess.run(["pbcopy"], input=text, encoding="utf-8")


environment = {
    **os.environ,
    "SDICH_CONFIG_DIR": str(work / "config"),
    "SDICH_STATE_DIR": str(work / "state"),
    "SDICH_SOCKET": "/tmp/sdich-test.sock",
    "SDICH_KEYRING": "off",
}
programs = app / "Contents" / "MacOS"
daemon = None


def sdich(*words):
    done = subprocess.run(
        [programs / "sdich", *words], env=environment, capture_output=True, encoding="utf-8", timeout=30
    )
    if done.returncode:
        raise RuntimeError(f"sdich {words}: {done.stderr}")
    return done.stdout


def status():
    return json.loads(sdich("status", "--json"))


def popup():
    return status()["popup"] or {}


def windows(pid):
    done = subprocess.run([work / "windows", str(pid)], capture_output=True, encoding="utf-8")
    return json.loads(done.stdout)


def icon():
    # The icons beside a selection are 60 by 28, and the menu bar icon is not.
    return next((w for w in windows(daemon.pid) if (round(w[2]), round(w[3])) == (60, 28)), None)


def popup_window():
    return next((w for w in windows(daemon.pid) if 200 < w[2] < 700 and w[3] > 60), None)


def settings(**values):
    lines = {"language": '"vi"', "appearance": '"dark"', "chain": '["custom"]', **values}
    text = "".join(f"{name} = {value}\n" for name, value in lines.items())
    text += f'[providers.custom]\nbase_url = "http://127.0.0.1:{PORT}"\nmodel = "mock"\n'
    (work / "config").mkdir(exist_ok=True)
    (work / "config" / "config.toml").write_text(text, encoding="utf-8")


class Browser:
    def __init__(self, name, path="page"):
        global active_fixture
        self.name = name
        self.fixture = f"{name}-{path}"
        active_fixture = self.fixture
        report.clear()
        url = f"http://127.0.0.1:{PAGES}/{path}?fixture={self.fixture}"
        if name == "chrome":
            command = ["open", "-n", "-a", BROWSERS[name], "--args", f"--user-data-dir={work}/{name}-{path}"]
            command += ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain", f"--app={url}"]
        else:
            command = ["open", "-a", BROWSERS[name], url]
        subprocess.run(command, check=True)
        # The first start of an app on a fresh Mac can take more than a minute.
        if not until(120, lambda: report.get("fixture") == self.fixture and "left" in report):
            raise RuntimeError(f"{name} did not open the page")
        time.sleep(3)
        own_report = report.copy()
        if path == "password":
            visible = own_report.get("password") is True and "left" in own_report and "top" in own_report
        else:
            visible = own_report.get("value") == TEXT and "left" in own_report and "top" in own_report
        if not visible:
            raise RuntimeError(f"BLOCKED: {name} {path} fixture not visible (browser may be showing a system dialog)")
        subprocess.run(["open", "-a", BROWSERS[name]], check=True)
        if not until(10, lambda: report.get("fixture") == self.fixture and report.get("focused") is True):
            raise RuntimeError(f"BLOCKED: {name} {path} fixture did not focus after activation")
        time.sleep(0.7)

    def select(self):
        if report.get("fixture") != self.fixture or report.get("focused") is not True:
            raise RuntimeError(f"BLOCKED: {self.name} {self.fixture} is not focused before drag")
        drag(report["right"] + 8, report["left"] - 6, report["top"])

    def close(self):
        subprocess.run(["pkill", "-x", BROWSERS[self.name]])
        time.sleep(2)


def in_browser(name):
    print(f"== {name}", flush=True)
    browser = Browser(name)
    try:
        clipboard("copied before")
        blurs = report["blurs"]
        browser.select()
        check(f"{name}: a drag selects the text", until(5, lambda: report.get("selected") == TEXT), report)
        found = until(5, icon)
        picture(f"{name}-icons")
        if check(f"{name}: icons beside the selection", found, windows(daemon.pid)):
            click(found[0] + 14, found[1] + found[3] / 2)
            done = until(8, lambda: popup().get("phase") == "done")
            check(f"{name}: a click on the icon translates", done, popup())
            check(f"{name}: the right text", popup().get("source") == TEXT, popup().get("source"))
            picture(f"{name}-popup")
            check(f"{name}: the page never lost the focus", report["blurs"] == blurs and report["focused"], report)
            window = popup_window()
            if check(f"{name}: the popup is a window of sdich", window, windows(daemon.pid)):
                click(window[0] + 110, window[1] + window[3] - 26)
                replaced = until(5, lambda: report["value"] == TRANSLATED)
                check(f"{name}: Replace changes the text", replaced, report["value"])
                check(f"{name}: no Enter and no lost focus", report["enters"] == 0 and report["blurs"] == blurs, report)
                picture(f"{name}-replaced")
            sdich("close")
        check(f"{name}: the clipboard has its old content", clipboard() == "copied before", clipboard())

        browser.select()
        if report.get("selected") != report["value"]:
            press("A", "command")
        time.sleep(0.5)
        source = report["value"]
        press("D", "control", "option")
        done = until(8, lambda: popup().get("phase") == "done" and popup().get("source") == source)
        check(f"{name}: the hotkey translates", done, popup())
        picture(f"{name}-hotkey")
        sdich("close")
        time.sleep(0.5)
        press("R", "control", "option")
        replaced = until(8, lambda: report["value"] == f"[dịch] {source}")
        check(f"{name}: the hotkey replaces", replaced, report["value"])
        time.sleep(1)
        check(f"{name}: the clipboard is still the old one", clipboard() == "copied before", clipboard())
        sdich("close")
    finally:
        browser.close()


def password(name):
    print(f"== {name}, a password", flush=True)
    browser = Browser(name, "password")
    try:
        clipboard("copied before")
        click(report["left"], report["top"])
        press("D", "control", "option")
        until(5, lambda: popup().get("phase") == "failed")
        check(f"{name}: a password is not read", popup().get("source") in ("", None), popup())
        check(f"{name}: a password is not copied", clipboard() == "copied before", clipboard())
        sdich("close")
    finally:
        browser.close()


def text_edit():
    print("== TextEdit", flush=True)
    file = work / "sdich-test.txt"
    file.write_text(f"{TEXT}\n")
    subprocess.run(["open", "-a", "TextEdit", file], check=True)
    pid = until(120, lambda: subprocess.run(["pgrep", "-x", "TextEdit"], capture_output=True, text=True).stdout)
    window = pid and until(60, lambda: windows(int(pid.split()[0])))
    if not check("TextEdit: the file opens", window):
        return picture("textedit-not-open")
    try:
        time.sleep(3)
        left, top, width, height = window[0]
        click(left + width / 2, top + height - 40)
        clipboard("copied before")
        drag(left + min(width - 20, 320), left + 2, top + 40)
        found = until(5, icon)
        picture("textedit-icons")
        check("TextEdit: icons beside the selection", found, windows(daemon.pid))
        sdich("close")
        press("A", "command")
        time.sleep(0.5)
        press("D", "control", "option")
        done = until(8, lambda: popup().get("phase") == "done" and popup().get("source", "").strip() == TEXT)
        check("TextEdit: the hotkey translates", done, popup())
        picture("textedit-popup")
        sdich("close")
        time.sleep(0.5)
        press("R", "control", "option")
        time.sleep(3)
        check("TextEdit: the clipboard is still the old one", clipboard() == "copied before", clipboard())
        press("A", "command")
        press("C", "command")
        replaced = until(5, lambda: clipboard().strip() == TRANSLATED)
        check("TextEdit: the hotkey replaces", replaced, clipboard())
        sdich("close")
    finally:
        subprocess.run(["pkill", "-9", "-x", "TextEdit"])


def launch_daemon():
    log = open(results / "daemon.txt", "a")
    try:
        return subprocess.Popen([programs / "sdich-daemon", "--background"], env=environment,
                                stdout=log, stderr=log)
    finally:
        log.close()


def status_command():
    return [programs / "sdich", "status", "--json"]


def start():
    global daemon
    daemon = launch_daemon()
    try:
        wait_for_daemon(daemon, status_command(), environment)
    except Exception:
        stop_owned_daemon(daemon)
        raise

def stop_owned_daemon(process):
    if process is None or process.poll() is not None:
        return
    process.kill()
    process.wait()


def cleanup(owned_daemon, mock_process, page_server, page_thread_started=True):
    cleanup_errors = []
    if owned_daemon is not None and owned_daemon.poll() is None:
        try:
            quit_verified(owned_daemon.pid)
            owned_daemon.wait(timeout=10)
        except Exception as error:
            cleanup_errors.append(f"daemon quit: {error}")
            try:
                stop_owned_daemon(owned_daemon)
            except Exception as stop_error:
                cleanup_errors.append(f"daemon stop: {stop_error}")
    try:
        if mock_process is not None:
            mock_process.kill()
            mock_process.wait()
    except Exception as error:
        cleanup_errors.append(f"mock stop: {error}")
    if page_server is not None:
        if page_thread_started:
            try:
                page_server.shutdown()
            except Exception as error:
                cleanup_errors.append(f"page server shutdown: {error}")
        try:
            page_server.server_close()
        except Exception as error:
            cleanup_errors.append(f"page server close: {error}")
    return cleanup_errors



def own_windows():
    global readiness_failed
    print("== the window", flush=True)
    for appearance in ["light", "dark"]:
        sdich("quit")
        daemon.wait(10)
        settings(appearance=f'"{appearance}"')
        try:
            start()
        except Exception:
            readiness_failed = True
            raise
        for page in ["input", "providers", "settings"]:
            sdich(page)
            check(f"{appearance}: the {page} page opens", until(5, lambda: status()["window"]), status()["window"])
            time.sleep(1)
            picture(f"window-{page}-{appearance}")


def cpu_seconds(pid):
    done = subprocess.run(["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, encoding="utf-8")
    minutes, seconds = done.stdout.strip().rsplit(":", 1)
    return int(minutes.split(":")[-1]) * 60 + float(seconds)


def lifecycle():
    print("== idle and quit", flush=True)
    item = pathlib.Path.home() / "Library/LaunchAgents/io.github.luukhoahoc.sdich.plist"
    check("sdich starts at login", item.exists() and str(programs / "sdich-daemon") in item.read_text(), item)
    time.sleep(3)
    before = cpu_seconds(daemon.pid)
    time.sleep(8)
    used = cpu_seconds(daemon.pid) - before
    check("no measurable work while idle for 8 s", used <= 0.05, f"{used:.2f} s of CPU")
    sdich("quit")
    check("sdich quits", until(5, lambda: daemon.poll() is not None))

def first_start():
    """Opened as an app, sdich has its own permissions, and it has none yet."""
    print("== the first start", flush=True)
    subprocess.run(["open", "-n", app], check=True)
    found = until(20, lambda: subprocess.run(["pgrep", "-x", "sdich-daemon"], capture_output=True, text=True).stdout)
    if check("the app opens", found):
        pid = int(found.split()[0])
        check("it shows a window", until(20, lambda: windows(pid)), windows(pid))
        time.sleep(2)
        picture("first-start")
        subprocess.run(["kill", str(pid)])


def quit_verified(pid):
    current = status()
    if current.get("pid") != pid:
        raise RestartFailure(f"refusing quit: expected pid={pid} reported={current.get('pid')}")
    sdich("quit")


def main():
    global daemon
    print("== independent restart cycles", flush=True)
    settings()
    try:
        cycles = run_restart_cycles(launch_daemon, status_command(), environment, quit_verified,
                                    lambda appearance: settings(appearance=f'"{appearance}"'),
                                    socket_state=lambda: "open" if pathlib.Path(environment["SDICH_SOCKET"]).exists()
                                    else "closed",
                                    record_cycle=lambda record: print(f"restart cycle: {record}", flush=True))
    except RestartFailure as error:
        check("independent restart cycles", False, str(error))
        return 1
    except Exception as error:
        check("independent restart cycles", False, repr(error))
        return 1

    pages = None
    page_thread_started = False
    mock = None
    try:
        subprocess.run(["swiftc", "-O", root / "tests/macos/windows.swift", "-o", work / "windows"], check=True)
        pages = http.server.ThreadingHTTPServer(("127.0.0.1", PAGES), Pages)
        page_thread = threading.Thread(target=pages.serve_forever, daemon=True)
        page_thread.start()
        page_thread_started = True
        mock = subprocess.Popen([sys.executable, root / "tests" / "e2e" / "mock.py", str(PORT), str(work)])
        settings()
        start()
        check("sdich starts", status()["pid"] == daemon.pid)
        parts = [lambda name=name: in_browser(name) for name in BROWSERS]
        parts += [lambda name=name: password(name) for name in BROWSERS]
        for part in [*parts, text_edit, own_windows, lifecycle, first_start]:
            if readiness_failed:
                break
            try:
                part()
            except Exception as error:  # Preserve independent GUI evidence without capturing private screens.
                check(getattr(part, "__name__", "part"), False, repr(error))
    except Exception as error:
        check("GUI setup or startup", False, repr(error))
    finally:
        for cleanup_error in cleanup(daemon, mock, pages, page_thread_started):
            check("cleanup", False, cleanup_error)
    print(f"{len(failed)} checks failed" if failed else "all checks passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
