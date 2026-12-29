#!/usr/bin/env python3
"""Uses sdich in a KWin of its own, with real keys and clicks: tests/e2e/plasma.py [TEST...]

KWin draws into memory and has its own bus, settings and clipboard, so the desktop stays free. Needs
Plasma 6, yad, konsole, spectacle, wl-clipboard, tesseract and ImageMagick. Build first: cargo build --release.
SHOT=DIR keeps pictures.
"""

import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

root = pathlib.Path(__file__).resolve().parents[2]
programs = pathlib.Path(os.environ.get("SDICH_BIN", root / "target/release"))
A, C, D, E, J, T, Y = 30, 46, 32, 18, 36, 20, 21
ENTER, ESCAPE, CTRL, SHIFT, ALT, SUPER = 28, 1, 29, 42, 56, 125
BUS = """<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/>
<allow own="*"/></policy></busconfig>"""


def outside():
    """Starts this file again on a bus of its own."""
    # Short, because the path of a socket has at most 107 bytes.
    work = pathlib.Path(tempfile.mkdtemp(prefix="kd-", dir=os.environ["XDG_RUNTIME_DIR"]))
    (work / "bus.conf").write_text(BUS)
    for name in ["config", "data", "state", "cache", "bin", "sdich"]:
        (work / name).mkdir()
    # Keeps the messages of the tests off the desktop and in a file.
    notify = work / "bin/notify-send"
    notify.write_text(f'#!/bin/sh\nfor last; do :; done\necho "$last" >>"{work}/notes"\n')
    notify.chmod(0o755)
    env = {k: v for k, v in os.environ.items() if k not in ["WAYLAND_DISPLAY", "DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE"]}
    env |= {
        "SDICH_PLASMA_TEST": str(work),
        "XDG_RUNTIME_DIR": str(work),
        "XDG_CONFIG_HOME": str(work / "config"),
        "XDG_DATA_HOME": str(work / "data"),
        "XDG_STATE_HOME": str(work / "state"),
        "XDG_CACHE_HOME": str(work / "cache"),
        "XDG_CURRENT_DESKTOP": "KDE",
        "XDG_SESSION_TYPE": "wayland",
        "KDE_FULL_SESSION": "true",
        "KDE_SESSION_VERSION": "6",
        "PATH": f"{work}/bin:{os.environ['PATH']}",
        "QT_FORCE_STDERR_LOGGING": "1",
        "SDICH_CONFIG_DIR": str(work / "sdich"),
        "SDICH_STATE_DIR": str(work / "state/sdich"),
        "SDICH_SOCKET": str(work / "sdich.sock"),
        "SDICH_KEYRING": "off",
    }
    try:
        command = ["dbus-run-session", f"--config-file={work}/bus.conf", sys.executable, __file__, *sys.argv[1:]]
        return subprocess.run(command, env=env).returncode
    finally:
        shutil.rmtree(work, ignore_errors=True)


if "SDICH_PLASMA_TEST" not in os.environ:
    sys.exit(outside())

work = pathlib.Path(os.environ["SDICH_PLASMA_TEST"])
children = []


def start(*command, log="log", **more):
    child = subprocess.Popen(command, stdout=open(work / log, "a"), stderr=subprocess.STDOUT, **more)
    children.append(child)
    return child


def out(*command, **more):
    done = subprocess.run(command, capture_output=True, text=True, timeout=30, **more)
    return done.stdout


def until(seconds, look):
    end = time.time() + seconds
    while True:
        found = look()
        if found or time.time() > end:
            return found
        time.sleep(0.03)


def check(name, passed, detail=""):
    if not passed:
        raise AssertionError(f"{name}: {detail}" if detail != "" else name)


def ok(text):
    print("ok:", text, flush=True)


def sdich(*words):
    return out(programs / "sdich", *words)


def status():
    return json.loads(sdich("status", "--json"))


def popup(field=None):
    now = status().get("popup")
    return now if field is None or now is None else now[field]


def bus(*words):
    done = subprocess.run(["busctl", "--user", "call", *words], capture_output=True, text=True)
    return done.stdout.strip() or done.stderr.strip()


def effect(name="sdich"):
    return bus("org.kde.KWin", "/Effects", "org.kde.kwin.Effects", "isEffectLoaded", "s", name) == "b true"


asked = 0


def windows():
    """Every window that KWin shows, the ones of sdich without a frame too."""
    global asked
    asked += 1
    mark = f"SDICH-TEST-{asked}:"
    script = work / f"look-{asked}.js"
    script.write_text(
        f"""console.log("{mark}" + JSON.stringify(workspace.windowList().map(w => ({{
        cls: String(w.resourceClass), title: String(w.caption), active: w === workspace.activeWindow,
        x: w.frameGeometry.x, y: w.frameGeometry.y, w: w.frameGeometry.width, h: w.frameGeometry.height}}))))"""
    )
    at = ["org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting"]
    number = bus(*at, "loadScript", "ss", str(script), script.stem).split()[-1]
    bus("org.kde.KWin", f"/Scripting/Script{number}", "org.kde.kwin.Script", "run")
    look = lambda: re.search(re.escape(mark) + r"(.*)", (work / "kwin.log").read_text(errors="replace"))
    if not until(0.2, look):
        bus(*at, "start")  # Another script has the same number.
    found = until(3, look)
    bus(*at, "unloadScript", "s", script.stem)
    check("KWin tells its windows", found)
    return json.loads(found[1])


def surfaces():
    return [w for w in windows() if w["cls"] == "sdich-daemon" and w["w"] > 1]


def window(title):
    return next((w for w in windows() if w["title"].startswith(title)), None)


def active():
    return next((w["title"] for w in windows() if w["active"]), None)


def primary():
    return out("wl-paste", "-p", "-n")


def clipboard():
    return out("wl-paste", "-n")


def copy(text, *more):
    subprocess.run(["wl-copy", *more], input=text, text=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def shot(name):
    if folder := os.environ.get("SHOT"):
        time.sleep(0.4)
        file = pathlib.Path(folder).resolve() / f"{name}.png"
        subprocess.run(["spectacle", "-b", "-n", "-f", "-o", file], capture_output=True, timeout=20)
        until(5, file.exists)


def editor(name, text):
    """A window with a text in it, all of it selected."""
    (work / f"{name}.txt").write_text(text)
    title = f"sdich test {name}"
    child = start("yad", f"--title={title}", "--text-info", "--editable", "--wrap", "--width=600", "--height=260",
                  f"--filename={work}/{name}.txt", "--button=OK:0")
    check("the editor opens", until(8, lambda: active() == title), active())
    time.sleep(0.3)
    select_all(text)
    return child


def select_all(text=None):
    keys.keys(CTRL, A)
    if text is not None:
        check("the text is selected", until(3, lambda: primary() == text), primary())
    time.sleep(0.2)
    return primary()


def done():
    check("a translation comes", until(5, lambda: popup("phase") == "done"), popup())
    return popup("text")


def close(*editors):
    sdich("close")
    for child in editors:
        child.kill()
        child.wait()
    time.sleep(0.3)


def restart():
    sdich("quit")
    time.sleep(0.3)
    sdich("start")


def surface():
    """The popup, when it has its last size."""
    time.sleep(0.4)
    found = surfaces()
    check("one popup is there", len(found) == 1, found)
    return found[0]


def click(area, x, y):
    """Clicks in a window. A negative number counts from the right or the bottom."""
    keys.click(area["x"] + x + (area["w"] if x < 0 else 0), area["y"] + y + (area["h"] if y < 0 else 0))


# --- The tests ---


def reading():
    text = "An idle window draws nothing."
    one = editor("one", text)
    keys.move(900, 500)
    keys.keys(SUPER, SHIFT, D)
    check("the translation is right", done() == f"[dịch] {text}", popup())
    area = surface()
    near = abs(area["x"] - 900) < 60 and abs(area["y"] - 500) < 60 or area["y"] + area["h"] <= 500
    check("the popup is at the pointer", near, area)
    check("the app keeps the focus", active() == "sdich test one", active())
    shot("popup")
    ok("AC-1 Super+Shift+D shows the translation at the pointer, and the app keeps the focus")
    keys.keys(SUPER, SHIFT, D)
    check("the same key closes it", until(2, lambda: popup() is None))
    ok("AC-1 the same key closes it")
    # Around the moment when the icon opens, 0.25 seconds after the selection.
    pid = status()["pid"]
    for step in range(24):
        copy("something else", "-p")
        time.sleep(0.1)
        keys.keys(CTRL, A)
        time.sleep(0.18 + step * 0.01)
        keys.keys(SUPER, SHIFT, D)
        check("it opens every time", until(3, lambda: popup("phase") == "done"), f"round {step}, {status()}")
        sdich("close")
    check("sdich runs on", status()["pid"] == pid)
    ok("AC-1 the key works at every moment of the icons")

    # KWin counts its scripts for the number of a new one, so this gives every new one a used number.
    at = ["org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting"]
    (work / "idle.js").write_text("// Stays loaded.")
    for name in ["idle-1", "idle-2"]:
        number = bus(*at, "loadScript", "ss", str(work / "idle.js"), name).split()[-1]
        bus("org.kde.KWin", f"/Scripting/Script{number}", "org.kde.kwin.Script", "run")
    bus(*at, "unloadScript", "s", "idle-1")
    for _ in range(5):
        keys.keys(SUPER, SHIFT, D)
        check("it opens", until(1.5, lambda: popup("phase") == "done"), status())
        sdich("close")
        time.sleep(0.2)
    bus(*at, "unloadScript", "s", "idle-2")
    ok("AC-1 the key works beside other scripts of KWin")
    close(one)


def picking():
    config = work / "sdich/config.toml"
    before = config.read_text()
    two = before.replace('chain = ["custom"]', 'chain = ["custom", "ollama"]')
    config.write_text(f'{two}[providers.ollama]\nbase_url = "http://127.0.0.1:{port}"\nmodel = "second"\n')
    restart()
    text = "Pick who translates this."
    one = editor("one", text)
    try:
        keys.move(400, 300)
        keys.keys(SUPER, SHIFT, D)
        done()
        check("the first provider answers", popup("provider") == "custom", popup())
        click(surface(), 205, 24)
        check("the list opens", until(2, lambda: popup("providers")), popup())
        surface()
        shot("providers")
        click(surface(), 60, 108)
        check("the picked one answers", until(5, lambda: popup("provider") == "ollama"), popup())
        model = json.loads((work / "requests").read_text().splitlines()[-1])["model"]
        check("with its own model", model == "second", model)
        surface()
        shot("picked")
        close()
        select_all(text)
        keys.keys(SUPER, SHIFT, D)
        done()
        check("the next one asks the first provider again", popup("provider") == "custom", popup())
        check("the order is as before", 'chain = ["custom", "ollama"]' in config.read_text(), config.read_text())
        ok("a provider picked in the popup counts for that text only")
    finally:
        close(one)
        config.write_text(before)
        restart()


def replacing():
    text = "xin chào mọi người"
    one = editor("one", text)
    copy("keep me")
    keys.keys(SUPER, ALT, D)
    check("it is replaced", until(6, lambda: popup("replaced")), popup())
    check("the clipboard is as before", clipboard() == "keep me", clipboard())
    close()
    got = select_all()
    check("the field has the translation", got == f"[dịch] {text}", got)
    ok("AC-2 Super+Alt+D replaces exactly the selection and keeps the clipboard")
    close(one)

    one = editor("one", text)
    for key in [SUPER, ALT, D]:
        keys.key(key, True)
    keys.key(D, False)
    time.sleep(1)
    check("it waits for the keys", popup() and not popup("replaced"), popup())
    keys.key(ALT, False)
    keys.key(SUPER, False)
    check("then it is replaced", until(3, lambda: popup("replaced")), popup())
    close()
    got = select_all()
    check("the field has the translation", got == f"[dịch] {text}", got)
    ok("AC-2 a hotkey that is still held does not spoil the paste")
    close(one)

    text = "hẹn gặp lại bạn"
    two = editor("two", text)
    (work / "delay").write_text("2")
    keys.keys(SUPER, ALT, D)
    time.sleep(0.4)
    other = editor("other", "another window")
    check("an answer comes", until(6, lambda: popup("phase") == "done"), popup())
    time.sleep(0.5)
    check("it says why", popup("note") == "Not pasted: you moved to another window.", popup())
    close()
    keys_before = select_all()
    keys.keys(SUPER, ALT, D)
    time.sleep(0.4)
    copy("something else", "-p")
    check("an answer comes", until(6, lambda: popup("phase") == "done"), popup())
    time.sleep(0.5)
    check("it says why", "selection changed" in (popup("note") or ""), popup())
    (work / "delay").write_text("0")
    close()
    check("the text is as before", select_all() == keys_before, primary())
    ok("AC-2 nothing is pasted after the selection changed")
    check("the other window is as before", select_all() == "another window", primary())
    ok("AC-2 nothing is pasted after a move to another window")
    close(two, other)

    copy("xin chào", "-p")
    term = start("konsole", "--nofork", "-e", "sh", "-c", f"cat >{work}/term.out")
    check("konsole opens", until(10, lambda: any(w["cls"] == "org.kde.konsole" and w["active"] for w in windows())), windows())
    time.sleep(0.5)
    copy("xin chào", "-p")
    keys.keys(SUPER, ALT, D)
    done()
    time.sleep(0.3)
    check("it says why", popup("note") == "Not pasted: this is a terminal.", popup())
    check("nothing reached the terminal", (work / "term.out").read_text() == "")
    ok("AC-2 Konsole gets no paste")
    close(term)


def clicking_outside():
    text = "Small tools outlast large ones."
    one = editor("one", text)
    field = window("sdich test one")
    # In the editor, left of where the popup opens.
    beside = field["x"] + 60, field["y"] + field["h"] - 90

    def show():
        keys.move(900, 560)
        keys.keys(SUPER, SHIFT, D)
        done()
        check("KWin watches the clicks", until(2, effect))
        return surface()

    area = show()
    click(area, 150, 45)
    time.sleep(0.4)
    check("a click inside keeps it", popup() and len(surfaces()) == 1)
    ok("AC-3 a click inside keeps the popup")

    keys.click(*beside)
    check("a click outside closes it", until(2, lambda: popup() is None and not surfaces()), popup())
    check("KWin watches no more", until(2, lambda: not effect()))
    select_all(text)
    show()
    # The same press selects text in the window below. The first line is there.
    left, top = field["x"] + 14, field["y"] + field["h"] - 260 + 24
    copy(text, "-p")
    keys.move(left, top)
    keys.button(True)
    for step in range(1, 9):
        keys.move(left + step * 12, top)
        time.sleep(0.02)
    keys.button(False)
    check("it closes", until(2, lambda: popup() is None), popup())
    part = until(2, lambda: primary() if primary() not in ["", text] else None)
    check("the window below got the press", part, primary())
    ok(f"AC-3 a click outside closes it, and the same press selects '{part}' below")

    select_all(text)
    area = show()
    click(area, -50, 22)
    check("it is pinned", until(2, lambda: popup("pinned")), popup())
    check("nobody watches", until(2, lambda: not effect()))
    keys.click(*beside)
    time.sleep(0.5)
    check("a pinned one stays", popup() and len(surfaces()) == 1)
    click(surface(), -50, 22)
    check("it is free again", until(2, lambda: popup("pinned") is False and effect()), popup())
    keys.click(*beside)
    check("and closes", until(2, lambda: popup() is None), popup())
    ok("AC-3 a pinned popup stays, and closes again after unpinning")

    select_all(text)
    show()
    os.kill(status()["pid"], signal.SIGKILL)
    time.sleep(0.3)
    sdich("start")
    check("a new sdich cleans up", until(3, lambda: not effect()))
    show()
    keys.click(*beside)
    check("and works", until(2, lambda: popup() is None), popup())
    ok("AC-3 it works after a crash with an open popup")
    close(one)


def icons():
    text = "Good tools stay out of the way."
    one = editor("one", text)
    time.sleep(5)  # The icon of the first selection goes away.
    field = window("sdich test one")

    def show():
        copy("something else", "-p")
        time.sleep(0.6)
        keys.click(field["x"] + 300, field["y"] + field["h"] - 90)
        time.sleep(0.6)
        select_all(text)
        check("the icons show", until(3, surfaces))
        return surface()

    area = show()
    shot("icon")
    click(area, 15, 15)
    check("the first one translates", done() == f"[dịch] {text}", popup())
    ok("AC-4 the first icon beside a selection opens the translation")
    close()
    area = show()
    click(area, -15, 15)
    check("the second one replaces", until(6, lambda: popup("replaced")), popup())
    close()
    got = select_all()
    check("the field has the translation", got == f"[dịch] {text}", got)
    ok("AC-4 the second icon replaces the selection")

    # Selected by another program, so a click in the editor leaves the selection as it is.
    beside = field["x"] + 60, field["y"] + field["h"] - 90
    watched = lambda: effect("sdich-icon")

    def offer(text):
        keys.move(900, 560)
        copy(text, "-p")
        check("the icons show", until(3, surfaces))
        check("KWin watches the clicks", until(2, watched))

    for button in [0x110, 0x111]:
        offer(f"Kept after button {button}.")
        keys.click(*beside, button)
        check("a click outside closes them", until(1, lambda: not surfaces()), surfaces())
        check("KWin watches no more", until(2, lambda: not watched()))
        check("the selection is as before", primary() == f"Kept after button {button}.", primary())
        time.sleep(1)
        check("they stay away", not surfaces(), surfaces())
    # The menu of the right click. In the editor itself Escape would close the window.
    keys.keys(ESCAPE)
    ok("AC-4 a click outside closes the icons, also when the selection stays")

    keys.keys(SUPER, SHIFT, D)
    done()
    click(surface(), -50, 22)
    check("it is pinned", until(2, lambda: popup("pinned")), popup())
    keys.move(200, 100)
    copy("Icons beside a pinned popup.", "-p")
    check("both are there", until(3, lambda: len(surfaces()) == 2 and watched()), surfaces())
    keys.click(*beside)
    check("only the icons close", until(1, lambda: [w["w"] for w in surfaces()] == [420]), surfaces())
    check("the popup is still pinned", popup("pinned"), popup())
    ok("AC-4 the same click leaves a pinned popup open")
    close()

    text = "một câu chậm"
    close(one)
    one = editor("one", text)
    (work / "delay").write_text("2")
    check("the icons show", until(3, lambda: surfaces() and watched()))
    click(surface(), -15, 15)
    check("nobody watches a busy icon", until(1, lambda: not watched()))
    keys.click(field["x"] + 300, field["y"] + 10)
    time.sleep(0.5)
    check("a busy icon stays", len(surfaces()) == 1, surfaces())
    check("and replaces", until(6, lambda: popup("replaced")), popup())
    (work / "delay").write_text("0")
    ok("AC-4 a click outside does not stop a replacement")
    close(one)


ACCEL = ["org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel"]


def shortcut(program, command):
    answer = bus(*ACCEL, "shortcut", "as", "4", program, command, "", "")
    return int(answer.split()[2]) if answer.startswith("ai 1") else 0


def take(name, key):
    """Another program that has a key."""
    action = ["4", "other", name, "Other program", f"Do {name}"]
    bus(*ACCEL, "doRegister", "as", *action)
    bus(*ACCEL, "setShortcut", "asaiu", *action, "1", str(key), "2")


def hotkeys():
    super_, alt, shift = 0x10000000, 0x08000000, 0x02000000
    wanted = {"selection": super_ | shift | ord("D"), "replace": super_ | alt | ord("D"), "input": super_ | ord("Y"),
              "ocr": super_ | alt | ord("T"), "smart": super_ | alt | ord("E")}
    got = {command: shortcut("sdich", command) for command in wanted}
    check("KDE has the five keys", got == wanted, got)
    ok("AC-5 KDE has the five hotkeys")
    keys.keys(SUPER, ALT, E)
    check("Super+Alt+E works", until(2, lambda: "Smart editing is on" in notes()), notes())
    keys.keys(SUPER, ALT, E)
    keys.keys(SUPER, Y)
    check("Super+Y opens the window", until(8, lambda: active() == "sdich"), active())
    ok("AC-5 Super+Alt+E and Super+Y work")

    take("jump", super_ | ord("J"))
    sdich("settings")
    time.sleep(1)
    page = window("sdich")
    # The page is measured from its content; KWin's title bar is above it.
    bar = page["h"] - 520
    click(page, 60, bar + 192)
    of = lambda: status()["window"]["settings"]["hotkeys"]
    check("the page shows them", until(3, lambda: of()["keys"].get("selection") == "SUPER + SHIFT + D"), of())
    shot("hotkeys")

    def pick(x, y, *typed):
        click(page, x, bar + y)
        time.sleep(0.5)
        keys.keys(*typed)
        time.sleep(0.4)
        keys.keys(ENTER)

    # The third action has Super alone.
    pick(762, 169, J)
    check("a used key is refused", until(4, lambda: "Do jump (Other program)" in (of()["error"] or "")), of())
    check("its owner keeps it", shortcut("other", "jump") == super_ | ord("J") and shortcut("sdich", "input") == wanted["input"])
    ok(f"AC-5 {of()['error']}")
    pick(762, 169, C)
    check("a free key is taken", until(4, lambda: of()["keys"]["input"] == "SUPER + C" and not of()["busy"]), of())
    check("without an error", of()["error"] is None, of())
    keys.click(page["x"] + page["w"] - 20, page["y"] + 15)
    until(3, lambda: window("sdich") is None)
    keys.keys(SUPER, C)
    check("it works at once", until(5, lambda: active() == "sdich"), active())
    restart()
    check("it stays after a restart", until(3, lambda: shortcut("sdich", "input") == super_ | ord("C")))
    keys.keys(SUPER, C)
    check("and works", until(8, lambda: active() == "sdich"), active())
    ok("AC-5 a new key works at once and after a restart")

    # As on a first start, where another program has the key already.
    sdich("quit")
    for command in wanted:
        bus(*ACCEL, "unregister", "ss", "sdich", command)
    take("yell", super_ | ord("Y"))
    sdich("start")
    check("it says so", until(4, lambda: "SUPER + Y: Do yell (Other program)" in notes()), notes())
    check("the owner keeps it", shortcut("other", "yell") == super_ | ord("Y") and shortcut("sdich", "input") == 0)
    check("the others work", shortcut("sdich", "replace") == wanted["replace"])
    ok("AC-5 at the first start a used key stays with its owner")


def notes():
    file = work / "notes"
    return file.read_text() if file.exists() else ""


def region():
    picture = start("yad", "--title=sdich test image", "--picture", "--size=orig", "--width=760", "--height=300",
                    f"--filename={root}/fixtures/ocr/en-paragraph.png", "--no-buttons")
    check("the picture opens", until(8, lambda: active() == "sdich test image"), active())
    time.sleep(0.5)
    area = window("sdich test image")

    def ask():
        keys.keys(SUPER, ALT, T)
        time.sleep(3)

    ask()
    keys.keys(ESCAPE)
    time.sleep(1.5)
    check("nothing opens after Escape", popup() is None, popup())
    ok("AC-6 Escape cancels")
    ask()
    keys.move(area["x"] + 4, area["y"] + area["h"] - 296)
    keys.button(True)
    for step in range(1, 11):
        keys.move(area["x"] + 4 + (area["w"] - 8) * step / 10, area["y"] + area["h"] - 296 + 292 * step / 10)
        time.sleep(0.03)
    keys.button(False)
    time.sleep(0.5)
    keys.keys(ENTER)
    check("the text is read", until(10, lambda: "Small tools outlast large ones." in (popup("source") or "")), popup())
    check("and translated", done().startswith("[dịch] "), popup())
    check("the picture is gone", not list(work.glob("sdich-region-*")))
    ok("AC-6 a region is read and translated, and its picture is deleted")
    close(picture)


def panel():
    """The icon in the panel of Plasma. A person looks at the pictures."""
    start("/usr/lib/kactivitymanagerd")
    start("/usr/bin/kded6")
    time.sleep(1)
    start("plasmashell", "--no-respawn", log="shell.log")
    names = lambda: out("busctl", "--user", "get-property", "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher",
                        "org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")
    check("Plasma has an icon", until(20, lambda: "StatusNotifierItem" in names()), names())
    check("the panel opens", until(30, lambda: any(w["cls"] == "plasmashell" for w in windows())), windows())
    time.sleep(6)
    shot("panel")
    # The place of the icon in a new profile on this screen; the picture shows whether it still holds.
    keys.click(1012, 769)
    check("a click opens the window", until(8, lambda: active() == "sdich"), active())
    time.sleep(1)
    shot("panel-window")
    page = window("sdich")
    keys.click(page["x"] + page["w"] - 14, page["y"] + 14)
    check("the window closes", until(3, lambda: window("sdich") is None))
    keys.click(1012, 769, 0x111)
    time.sleep(1)
    shot("panel-menu")
    keys.keys(ESCAPE)
    ok("AC-7 the icon is in the panel of Plasma, and a click opens the window")


def colours():
    """Light and dark as Plasma has them, also after a change while sdich runs."""
    start("/usr/lib/xdg-desktop-portal-kde")
    time.sleep(1)
    start("/usr/lib/xdg-desktop-portal")
    time.sleep(1)
    config = work / "sdich/config.toml"
    before = config.read_text()
    config.write_text(before.replace('appearance = "dark"\n', ""))
    try:
        one = editor("one", "An idle window draws nothing.")
        first = True
        for scheme, name in [("BreezeLight", "light"), ("BreezeDark", "dark"), ("BreezeLight", "light")]:
            out("plasma-apply-colorscheme", scheme)
            time.sleep(1)
            if first:
                restart()
                time.sleep(1)
                first = False
            select_all()
            keys.move(900, 500)
            keys.keys(SUPER, SHIFT, D)
            done()
            area = surface()
            shot(f"colours-{name}")
            level = brightness(area)
            check(f"the popup is {name}", level > 200 if name == "light" else level < 60, level)
            sdich("close")
            time.sleep(0.4)
        ok("AC-9 sdich follows light and dark of Plasma, also while it runs")
        close(one)
    finally:
        config.write_text(before)
        restart()


def brightness(area):
    """Of the popup near its top edge, where it has no text."""
    file = work / "look.png"
    file.unlink(missing_ok=True)
    out("spectacle", "-b", "-n", "-f", "-o", str(file))
    check("a picture is there", until(5, file.exists))
    time.sleep(0.3)
    spot = f"4x2+{int(area['x'] + area['w'] / 2)}+{int(area['y'] + 5)}"
    return float(out("magick", str(file), "-crop", spot, "-colorspace", "Gray", "-format", "%[fx:mean*255]", "info:"))


def session():
    file = work / "config/autostart/sdich.desktop"
    check("it is there", file.exists())
    check("it starts sdich", f'Exec="{programs}/sdich" start --session' in file.read_text(), file.read_text())
    sdich("settings")
    until(8, lambda: active() == "sdich")
    time.sleep(1)
    page = window("sdich")
    shot("settings")
    setting = lambda: "autostart = true" in (work / "sdich/config.toml").read_text()
    for y in range(60, 500, 12):
        click(page, -44, page["h"] - 520 + y)
        time.sleep(0.15)
        if not file.exists():
            break
        keys.keys(ESCAPE)
    check("the switch removes it", not file.exists() and not setting())
    click(page, -44, page["h"] - 520 + y)
    check("and brings it back", until(2, lambda: file.exists() and setting()))
    click(page, -44, page["h"] - 520 + y)
    check("and removes it again", until(2, lambda: not file.exists() and not setting()))
    restart()
    time.sleep(0.5)
    check("a restart does not bring it back", not file.exists())
    ok("AC-8 the switch adds and removes the file, and a removed one stays away")


everything = [reading, picking, replacing, clicking_outside, icons, region, session, hotkeys, colours, panel]
picked = [test for test in everything if not sys.argv[1:] or test.__name__ in sys.argv[1:]]
port = 20000 + os.getpid() % 20000
(work / "delay").write_text("0")
(work / "sdich/config.toml").write_text(
    f"""language = "en"
appearance = "dark"
chain = ["custom"]
[providers.custom]
base_url = "http://127.0.0.1:{port}"
model = "mock"
"""
)
for file, folder in [("sdich.svg", "icons/hicolor/scalable/apps"), ("sdich.desktop", "applications")]:
    (work / "data" / folder).mkdir(parents=True)
    shutil.copy(root / "assets" / file, work / "data" / folder)
failed = []
try:
    # A copy has no capability. With it KWin hides the bus from its own programs.
    shutil.copy("/usr/bin/kwin_wayland", work / "kwin_wayland")
    start(work / "kwin_wayland", "--virtual", "--width", "1280", "--height", "800", "--no-lockscreen", "--socket",
          "wayland-k", log="kwin.log")
    check("KWin starts", until(15, (work / "wayland-k").exists))
    began = time.time()
    time.sleep(2)
    os.environ |= {"WAYLAND_DISPLAY": "wayland-k", "QT_QPA_PLATFORM": "wayland", "GDK_BACKEND": "wayland"}
    from kwin import Fake

    keys = Fake()
    start(sys.executable, str(root / "tests/e2e/mock.py"), str(port), str(work))
    time.sleep(0.5)
    print(sdich("start").strip(), flush=True)
    # In its first 20 seconds KWin does not look for new effects.
    time.sleep(max(1, 24 - (time.time() - began)))
    for test in picked:
        print(f"== {test.__name__}", flush=True)
        own = len(children)
        try:
            test()
        except Exception as error:
            print(f"FAIL: {test.__name__}: {error!r}\nnotes: {notes()}", flush=True)
            failed.append(test.__name__)
            for key in [CTRL, SHIFT, ALT, SUPER]:
                keys.key(key, False)
            shot(f"fail-{test.__name__}")
            for child in children[own:]:
                child.kill()
            restart()
finally:
    sdich("quit")
    if os.environ.get("SHOT"):
        for log in work.glob("*.log"):
            shutil.copy(log, os.environ["SHOT"])
    for child in reversed(children):
        child.kill()
print(f"failed: {', '.join(failed)}" if failed else "all passed", flush=True)
sys.exit(bool(failed))
