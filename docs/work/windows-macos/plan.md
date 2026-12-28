# Plan: sdich on Windows and macOS, release 0.2.0

## Approach

- **One interface.** `sdich-platform` gets a `Desktop` interface: pointer, monitors, active window, selection, clipboard, paste, selection watcher, hotkeys, click outside. Today's Hyprland code moves behind it unchanged. `daemon.rs`, `settings.rs`, `window.rs`, `hotkeys.rs` stop naming Hyprland.
- **Popup.** Hyprland keeps its layer surface. Windows and macOS use GPUI's `WindowKind::PopUp` with `focus: false`.
- **Reading.** Windows: UI Automation, then a guarded copy. macOS: the Accessibility interface, then a guarded copy.
- **Tray and hotkeys.** `tray-icon` 0.29.0 and `global-hotkey` 0.11.0 (MIT or Apache-2.0) on Windows and macOS. Linux keeps `ksni` and Hyprland's binds.
- **Command line to daemon.** The same JSON lines, over a named pipe on Windows and the Unix socket elsewhere.

**Costly to change later**

- App id `io.github.luukhoahoc.sdich`: macOS permissions and the Windows installer remember it.
- Settings folder: `%APPDATA%\sdich` on Windows, `~/Library/Application Support/sdich` on macOS.
- The macOS signing certificate. A new one makes every user grant the permission again.
- Default hotkeys and file names of the downloads.

## Riskiest slice

Phase 1, on both systems before anything else is built: select text in another app, open a popup, click its button, and paste over the selection while the other app keeps the focus.

- **Fallback on Windows** when the click cannot be kept from activating: give the focus back to the app before the paste. This does not change a rule of the spec, but it can flicker, so the author sees it first.
- **Fallback on macOS** when CI cannot test the permission: the colleague with the Intel Mac runs the test page.
- **Stop:** if neither way works on a system, that system leaves 0.2.0 and the spec goes back to the author.

## Tasks

### First: 0.1.0 for Hyprland (the author's order of 2026-12-27)
- [x] R1: CI builds on the oldest Ubuntu runner, so that the file starts on older systems too
- [x] R2: One archive with programs, menu entry, icon and licences
- [x] R3: CI starts the programs on a clean Arch, Fedora and Debian
- [x] R4: README: install without a build, update, checksum, roadmap with Windows and macOS first
- [x] R5: Desktop tests with the file that GitHub built
- [x] R6: Publish, then install from the public link and check the file's origin

### Phase 0: ground work
- [x] T1 (AC-2): CI for Linux: format, lint, tests, release build (comes with R1)
- [x] T2 (AC-2): CI builds and tests core and command line on Windows and macOS
- [x] T3 (AC-1): Put today's Hyprland code behind the `Desktop` interface, no change in behaviour, all end-to-end checks pass
- [ ] T4 (AC-12): Settings, log and theme folders per system. Light and dark follow the system where there is no Omarchy

### Phase 1: proof, then stop for the author
- [x] T5 (AC-3, AC-4, AC-5): Windows: read, popup, click, paste on the test page, with the focus checked
- [x] T6 (AC-6, AC-7): macOS: the same on a CI runner
- [ ] T7 (AC-3, AC-4): The author runs the Windows proof on the real machine: Chrome, VS Code, Notepad
- [ ] T8: `proof.md` with what passed, failed and was not run

### Phase 2: Windows
- [ ] T9 (AC-3, AC-10): Selection through UI Automation on its own thread with a time limit; guarded copy as the last resort
- [ ] T10 (AC-5): Paste, with every clipboard format saved and restored
- [x] T11 (AC-3, AC-13): Icons beside a mouse selection, without work while idle
- [ ] T12 (AC-4, AC-9): Popup placement with scaling and several monitors, close on a click outside
- [ ] T13 (AC-11): Global hotkeys and their settings page
- [ ] T14: Tray, notifications, start with Windows, one running copy, named pipe
- [ ] T15 (AC-12): Keys in Credential Manager
- [ ] T16: Sample images of popup, settings and typing window on Windows, shown to the author before polishing
- [x] T17 (AC-14): Installer and zip, with uninstall
- [x] T18: **0.2.0-beta.1**, Windows and Linux
- [ ] **0.2.0-beta.2**: a late copy no longer replaces the clipboard

### Phase 3: macOS
- [ ] T19 (AC-6, AC-10): Selection through the Accessibility interface, guarded copy as the last resort
- [ ] T20 (AC-7): Paste and clipboard restore
- [ ] T21 (AC-8): First screen for the permission. Sample shown to the author first
- [ ] T22 (AC-6, AC-9, AC-13): Icons, popup over full-screen apps, several monitors
- [ ] T23 (AC-11, AC-12): Hotkeys, menu bar icon, start at login, Keychain
- [ ] T24 (AC-14): `sdich.app` for Apple silicon and Intel, signed with one lasting certificate, in a DMG
- [ ] T25: the next beta, with macOS

### Phase 4: release 0.2.0
- [ ] T26 (AC-15): AUR packages: `sdich-bin` and `sdich`
- [ ] T27 (AC-14, AC-16): One release workflow started by a tag: build, checksums, provenance, test of the published files
- [ ] T28 (AC-17): README: install per system, first-start warning, what each system lacks, updated agent prompt and roadmap
- [ ] T29: Independent review, fixes, full verification on one build
- [ ] T30: **0.2.0**, after the author's yes
- [ ] T31: Apply for free Windows signing at SignPath, which asks for a released project

## What the author does
- [x] Approve this direction
- [x] Allow commits and pushes to a separate branch, since Windows and macOS are tested in GitHub's CI. Merging into `main` and releasing are asked for each time
- [ ] Start Windows once for T7 and once for beta 1
- [ ] Ask the colleague with the Intel Mac for a test before beta 2
- [ ] AUR account, and later the decision on Apple's 99 USD a year

## Assets and provenance
New libraries: `tray-icon`, `global-hotkey`, `windows`, `objc2`, `uiautomation` when it proves useful. All MIT, Apache-2.0 or Zlib. Icons are drawn from `assets/sdich.svg`.
