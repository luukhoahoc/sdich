# Proof: sdich on Windows and macOS

## Built
Two small programs on the modules that the app will use, `crates/platform/src/windows/` and `crates/platform/src/macos/`. They read a selection, open a popup, take a click in it and paste over the selection: `crates/app/examples/windows_proof.rs` and `macos_proof.rs`.

| Step | State |
|---|---|
| Windows runner: Notepad, Chrome, Edge, Firefox, and by hotkey like a person (T5) | Passed, 51 checks |
| macOS 26 on Apple silicon: Safari, Chrome, Edge, Firefox, TextEdit, and by hotkey like a person (T6) | Passed, 64 checks |
| macOS 26 on Intel: Safari, Edge, Firefox, and by hotkey like a person (T6) | Passed |
| macOS 26 on Intel: Chrome | Passed in one run (f2dbc4a). In two others the runner did not open Chrome |
| macOS 26 on Intel: TextEdit | Not run: the runner never opened its window |
| The author's Windows: Chrome, VS Code, Notepad (T7) | Not run yet |
| The colleague's Intel Mac, with the question for the permission (AC-8) | Not run yet. The runners have the permission already |

## Evidence
- Commit b0a162a, https://github.com/luukhoahoc/sdich/actions/runs/52099911427: `evidence/windows-proof.txt`, `evidence/macos-apple-silicon.txt`, `evidence/macos-intel.txt`
- Commit f2dbc4a, with the same code in `crates/platform`: `evidence/macos-intel-chrome.txt`
- `evidence/windows-chrome-popup.png` and `evidence/macos-by-hand.png`: the popup, with the selection still marked

Each app has a control: the popup without the fix must take the focus with the same click. TextEdit on macOS is the exception, its control gave different results, so it is only noted.

## The real sdich on Windows
After the author approved the proof on 2026-12-27, the popup, icons, typing window, settings, hotkeys and tray of the Hyprland version were moved to Windows with the same interface code. Commit 0bc05db, https://github.com/luukhoahoc/sdich/actions/runs/52152550254:

- `evidence/windows-app.txt`: 63 checks by `tests/windows/app.py`, which uses the program like a person in Chrome, Edge, Firefox and Notepad
- `evidence/windows-popup-beside-hyprland.png`, `evidence/windows-settings-beside-hyprland.png`: the popup is 420 x 137 and the language list 420 x 294 pixels on both. The font is the one of the system
- `evidence/windows-google.mp4`: pictures of the runner's screen, with the pointer drawn in afterwards. Google translates
- `evidence/hyprland-e2e.txt`: the 18 end-to-end groups on Hyprland after the move. In an earlier run two groups failed once and passed in the next two runs, as v0.1.0 did

Not run on Windows yet: VS Code, 150 % scale, a second monitor, the start with the session, keys in Credential Manager, clicks on the tray icon, and a real machine. Reading a region of the screen is missing.

The author accepted the look on 2026-12-28 ("Ưng rồi nhé").

## Installer (T17)
Commit 5034935, https://github.com/luukhoahoc/sdich/actions/runs/52186267823, all jobs green in the second attempt. `evidence/windows-installer.txt`: 20 checks on a runner that never had sdich: install by hand in Vietnamese, translate, update while it runs, remove while it runs, and the zip. `evidence/windows-installer.png` shows the pages. AC-14 asks for the published file, so that part waits for the release.

In the first attempt the idle check failed with 0.031 s of CPU in 8 s, over the limit of 0.02 s. Four earlier runs and the second attempt gave 0.000 to 0.016 s, and Windows counts in steps of 0.016 s.

## Learned
- Google sometimes sends Vietnamese letters and accents apart. sdich pasted them like that, in 0.1.0 too. Fixed on this branch with a test.
- Version 0.1.0 lets a second daemon start beside the first on Linux: the lock was dropped as soon as the server listened. Fixed on this branch with a test.
- GPUI needs no change on either system. On Windows sdich answers `WM_MOUSEACTIVATE` before GPUI sees it. On macOS the popup is a panel that takes the keyboard only if needed.
- Windows: Notepad, Chrome and Edge tell their selection in 3 to 111 ms. Firefox tells nothing, so its text is copied, which took 0.3 to 1.1 s. T9 must make this faster.
- macOS: Safari and TextEdit tell their selection. Chrome, Edge and Firefox told nothing, so their text is copied: 0.13 to 0.5 s on Apple silicon, up to 1.5 s on the slow Intel runner.
- An app can copy later than sdich waited (0.4 s). The old clipboard was then lost. sdich now waits 1.5 s on both systems. An app that needs even longer still has this problem, and with nothing selected the answer takes that long. T9 and the macOS task look at it again.
- Firefox on Windows did not always say in time that a field is a password. Nothing was read and the clipboard did not change, but sdich had pressed Ctrl+C. T9 looks at this again.
- GPUI ends a program on macOS with exit code 0, whatever happened. One run was green with failed checks because of it. The proof now ends itself with the right code.
- Clipboards with pictures and files are saved by the same code, but only text was tested. That is part of T10.
- The core and the command line pass their tests on Windows and macOS. One path was shown with mixed slashes on Windows and is fixed.
