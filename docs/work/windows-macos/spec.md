# Spec: sdich on Windows and macOS, release 0.2.0

## Goal
sdich does its main job on Windows 11 and macOS as it does on Hyprland, and anyone can install it on the three systems without a compiler.

## Scope

**In**

1. Read: a hotkey or the icon opens the translation of the selected text beside the pointer.
2. Replace: a hotkey or the icon pastes the translation over the selection, and the clipboard gets its old content back.
3. The two icons beside a mouse selection, with the switches they have today.
4. Global hotkeys that sdich registers itself, changed in Settings, with a clear message when a key is taken.
5. The typing window, settings, providers, smart editing, both interface languages, light and dark.
6. API keys in Windows Credential Manager and the macOS Keychain.
7. Tray or menu bar icon, start with the system, one running copy.
8. macOS: a first screen that explains the Accessibility permission and notices when it is granted.
9. Downloads: a Windows installer and a zip, a macOS app for Apple silicon and Intel, a Linux archive, a package in the AUR, checksums.
10. CI that builds and tests the three systems on every push.

**Out of 0.2.0**

- Screen regions (OCR) on Windows and macOS. The entry is hidden there. Next release: the text recognition that each system already has.
- Automatic updates, Microsoft Store, Mac App Store, winget and Homebrew's main catalogue.
- Windows 10, Windows on ARM, Niri and Sway. Nothing blocks them on purpose; they are not tested.

**Default hotkeys** on Windows and macOS (Super+D belongs to Windows itself): Ctrl+Alt+D read, Ctrl+Alt+R replace, Ctrl+Alt+T typing window, Ctrl+Alt+E smart editing. On a Mac, Alt is Option.

## Acceptance criteria

"Test page" is a small app or page in `tests/` with known text. "By hand" steps are listed in `verification.md` as exact actions.

| ID | Criterion | Judge |
|---|---|---|
| AC-1 | Hyprland behaves as before | `tests/e2e/nested.sh`, all checks |
| AC-2 | Every push builds and tests Linux, Windows and macOS | The CI run is green on the three systems |
| AC-3 | Windows: a selection in Chrome, VS Code, Notepad and Word or WordPad opens in the popup with the right text | CI test on the test page; the author by hand in the named apps |
| AC-4 | Windows: opening the popup and clicking its buttons never takes the focus from the app | CI test that compares the foreground window before and after |
| AC-5 | Windows: replace changes exactly the selected text, sends no Enter, and text, picture and file clipboards come back | CI test on the test page |
| AC-6 | macOS: AC-3 in Safari, Chrome, TextEdit and VS Code | CI test on the test page; the colleague with the Intel Mac in the named apps |
| AC-7 | macOS: AC-4 and AC-5 | CI test on the test page |
| AC-8 | macOS without the permission: sdich says what is missing, opens the right settings page, and works after the switch without a restart | The colleague with the Intel Mac |
| AC-9 | The popup is whole and beside the pointer at 100 % and 150 % scale and on a second monitor | Placement tests; the author by hand on Windows |
| AC-10 | When reading fails, the clipboard is as it was. A password field is never read through a copy | CI test on the test page |
| AC-11 | A hotkey that another program holds is refused with a message, and the old one stays | CI test on Windows and macOS |
| AC-12 | A key is stored, read after a restart and deleted in each system store. The config and log hold neither the key nor the selected text | CI test on each system |
| AC-13 | With nothing open, sdich uses no measurable CPU for 8 s on Windows and macOS, icons on | CI measurement |
| AC-14 | A fresh Windows and a fresh macOS runner install the published file, translate "Good morning" and uninstall without leftovers besides the user's settings | CI job that downloads the release |
| AC-15 | A fresh Arch container installs the package and translates "Good morning" | CI job or container log |
| AC-16 | Every release file has a SHA-256 and a provenance record from GitHub | `gh attestation verify` on each file |
| AC-17 | The README has an install step per system, names the warning that appears and says what each system lacks | The author reads it |

## Risks and constraints

- **Clicks in the popup on Windows.** GPUI answers every mouse click with "activate this window" (`gpui_platform_windows-0.3.0/src/events.rs`, `WM_MOUSEACTIVATE`). Without a fix a click on Replace takes the focus away from the app. This is the first thing to prove.
- **Reading a selection.** Windows and macOS have no primary selection. sdich asks the accessibility interface first and copies only as a last resort. Some apps give nothing.
- **Slow apps.** Another project measured Chrome frozen for seconds by one kind of accessibility query. Queries run on their own thread with a time limit.
- **Unsafe code.** The workspace forbids it. System calls need it, so it is allowed in the two new system modules only.
- **Admin windows on Windows.** A normal program cannot read or paste into a program that runs as administrator. sdich says so.
- **Warnings at the first start.** Windows SmartScreen can warn about an unsigned new program. macOS asks the user to choose "Open Anyway" in its settings.
- **Money.** 0 USD in this plan. Apple's 99 USD a year is a separate decision that removes the macOS warning.
- **One Mac, with an Intel chip.** A colleague of the author tests on it. On Apple silicon only CI runs sdich, with the test page, and the README says so.
- **Privacy.** The installer and first screen say that text goes to the chosen provider.
- **Reference code.** `selection-hook` (MIT) documents the same problems on both systems. Ideas are taken with a mention; copied code would keep its licence notice.

## Open questions

None. The author decided on 2026-12-27: Windows first, then macOS, with a colleague's Intel Mac for the tests by hand.
