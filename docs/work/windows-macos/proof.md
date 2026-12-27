# Proof: sdich on Windows and macOS

## Built
**Windows:** `crates/app/examples/windows_proof.rs`, on the modules in `crates/platform/src/windows/` that the app will use. It reads a selection, opens a popup, takes a click in it and pastes over the selection.

| Step | State |
|---|---|
| Notepad, Chrome, Edge and Firefox on a Windows runner of GitHub (T5) | Passed, 51 checks |
| The same program used by hotkey and click, like a person | Passed in Notepad on the runner |
| The author's Windows: Chrome, VS Code, Notepad (T7) | Not run yet |
| macOS (T6) | Not built yet |

## Evidence
- `evidence/windows-proof.txt`: every check, commit 65cf756, https://github.com/luukhoahoc/sdich/actions/runs/52086280471
- `evidence/windows-chrome-popup.png`: the popup over Chrome, with the selection still marked

The control in each app opens the popup without the fix. The same click then takes the focus, so the check can fail.

## Learned
- GPUI needs no change. sdich answers `WM_MOUSEACTIVATE` before GPUI sees it.
- Notepad, Chrome and Edge tell their selection in 2 to 95 ms. The clipboard is not touched.
- Firefox tells nothing here, so its text is copied. The first time took 0.3 to 1.1 s in four runs. T9 must make this faster.
- Firefox did not always say in time that a field is a password. Nothing was read and the clipboard did not change, but sdich had pressed Ctrl+C. T9 looks at this again.
- Clipboards with pictures and files are saved by the same code, but only text was tested. That is part of T10.
- The core and the command line pass their tests on Windows and macOS. One path was shown with mixed slashes on Windows and is fixed.
