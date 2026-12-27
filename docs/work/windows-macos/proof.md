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

## Learned
- GPUI needs no change on either system. On Windows sdich answers `WM_MOUSEACTIVATE` before GPUI sees it. On macOS the popup is a panel that takes the keyboard only if needed.
- Windows: Notepad, Chrome and Edge tell their selection in 3 to 111 ms. Firefox tells nothing, so its text is copied, which took 0.3 to 1.1 s. T9 must make this faster.
- macOS: Safari and TextEdit tell their selection. Chrome, Edge and Firefox told nothing, so their text is copied: 0.13 to 0.5 s on Apple silicon, up to 1.5 s on the slow Intel runner.
- An app can copy later than sdich waited (0.4 s). The old clipboard was then lost. sdich now waits 1.5 s on both systems. An app that needs even longer still has this problem, and with nothing selected the answer takes that long. T9 and the macOS task look at it again.
- Firefox on Windows did not always say in time that a field is a password. Nothing was read and the clipboard did not change, but sdich had pressed Ctrl+C. T9 looks at this again.
- GPUI ends a program on macOS with exit code 0, whatever happened. One run was green with failed checks because of it. The proof now ends itself with the right code.
- Clipboards with pictures and files are saved by the same code, but only text was tested. That is part of T10.
- The core and the command line pass their tests on Windows and macOS. One path was shown with mixed slashes on Windows and is fixed.
