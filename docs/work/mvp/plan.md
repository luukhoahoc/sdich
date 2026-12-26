# Plan: mvp

## Approach

One Cargo workspace, two binaries.

| Crate | Holds | Depends on GPUI |
|---|---|---|
| `crates/core` (`sdich-core`) | providers, key pool, chain, direction, cache, config, keyring, key detection, OCR, theme, IPC messages, metadata-only log | no |
| `crates/platform` (`sdich-platform`) | the desktop functions, Hyprland first: pointer, monitors, active window, primary selection, clipboard, guarded paste, region capture | no |
| `crates/cli` (`sdich-cli`, binary `sdich`) | the command line. Starts the daemon when it is not running | no |
| `crates/app` (`sdich-app`, binary `sdich-daemon`) | GPUI popup, main window, socket server | yes |

- **Flow of a hotkey.** Hyprland runs `sdich selection`. The CLI writes one JSON line to a Unix socket. The daemon reads the primary selection, the pointer and the monitor, opens the popup in its loading state, translates on a background thread, then fills the popup.
- **UI dependency.** `gpui-kit = "1.1.0"` only. It pins GPUI 0.3.0 and the matching platform crate, so the versions cannot drift apart.
- **Popup.** A layer-shell surface with namespace `sdich-popup`, keyboard interactivity `None`, exclusive zone -1 (otherwise the bar's 26 px shift every margin), on the monitor that holds the pointer.
- **Hyprland access.** The daemon talks to Hyprland's own socket instead of starting `hyprctl`. When `HYPRLAND_INSTANCE_SIGNATURE` is missing it takes the newest instance directory.
- **Paste.** Through Hyprland's key dispatcher, aimed at the focused surface. `wtype` is not used: Omarchy's own clipboard binding documents that a physically held SUPER merges into a virtual keyboard's chord.
- **HTTP.** A blocking client on background threads. No async runtime besides GPUI's.
- **Model choice.** An OpenAI-compatible provider without a configured model asks the endpoint for its model list and picks a chat model. Hard-coded model names expire.
- **Theme.** The palette file is re-read when a window opens and once a second while one is open. With no window open there is no timer.

**Decisions that are costly to change later**

- Config file format, `~/.config/sdich/config.toml`: provider ids, chain order, and for each key only an id and its last 4 characters.
- Keyring entries: service `sdich`, user `<provider>/<key id>`.
- The command names, because they end up in the user's Hyprland binds.
- The layer namespace `sdich-popup`, because layer rules match on it.

**Findings after the direction gate** (the approved spec is unchanged; the author decides)

- **AC-3 contradicts itself at the screen edge.** With the pointer 10 px from the bottom-right corner, the popup's top-left corner cannot be within 24 px of the pointer while the whole popup is on screen. The build reads it as: the popup's nearest corner is within 24 px of the pointer, and the whole popup is on screen. Away from the edges that corner is the top-left one, as written.
- **GitHub Models no longer exists.** It was retired on 2026-07-30 (GitHub changelog of that date), and its endpoint now answers `200 OK` in plain text to any request, a fake key included. The build leaves this preset out, so AC-16 is checked against the spec's table without that row.
- **Gemini answers 400, not 401, to a bad key.** The key test reads that case as an invalid key. A 200 without the expected JSON never counts as valid.
- **AC-7 names `wtype`.** The test uses it to select text in the fixture, not to paste.
- **A read-only selection cannot be told apart from an editable one** on Wayland without accessibility APIs. `replace` on a read-only page sends a paste that the page ignores.

**Limits for this machine**

- The build stops if free disk falls below 6 GB (38 GB free at the start).
- End-to-end tests open windows on workspace 95 and move the pointer, so they run only while the author is away.
- Nothing is committed, pushed or published. The author's Hyprland config is not edited.

## Riskiest slice

The GPUI popup on this Hyprland: a layer-shell surface at the pointer, on the right monitor, that never takes keyboard focus, resizes to its text and renders Vietnamese. AC-1 to AC-4 prove it.

Fallback: Slint with a layer-shell backend. It replaces `crates/app` only and changes no criterion.

Second risk: the guarded paste (AC-7, AC-8, AC-9). Fallback: `replace` shows the popup with a Copy button. That would change AC-7, so it would go back to the direction gate.

## Tasks

- [ ] T1 (AC-1, AC-2, AC-3, AC-4): proof slice. Socket, CLI `selection`, daemon, popup, placement, `status --json`, `tests/e2e/{selection,placement,latency}.sh`
- [ ] T2 (AC-6, AC-17, AC-18, AC-19, AC-26): core translation. Direction, Google keyless, DeepL, OpenAI-compatible, key test, pool, chain, cache
- [ ] T3 (AC-15, AC-16, AC-20, AC-21, AC-22): keys. Presets, detection, import, keyring with session fallback, metadata-only log
- [ ] T4 (AC-5): popup actions. Close, copy, replace, open in window, toggle by hotkey
- [ ] T5 (AC-7, AC-8, AC-9): guarded paste with clipboard restore and terminal refusal
- [ ] T6 (AC-10, AC-11): main window, Translate tab
- [ ] T7 (AC-15, AC-16, AC-17, AC-21): main window, Providers tab
- [ ] T8 (AC-12, AC-13, AC-14): OCR from a file and from a region
- [ ] T9 (AC-23, AC-24): Omarchy palette, live change, fallback
- [ ] T10 (AC-25): `sdich setup hyprland`
- [ ] T11 (AC-28): apricot blossom mark: SVG, app icon, header
- [ ] T12 (AC-27): formatter, linter, tests, README

## Assets and provenance

- `gpui-kit` 1.1.0 and GPUI 0.3.0: Apache-2.0, crates.io.
- Icons bundled with `gpui-kit-assets` 1.1.0: from the same project.
- The apricot blossom mark: drawn as SVG for this project, no external source.
- `fixtures/ocr/*`: text written for this project, rendered locally.
- No code from Foxtran, Winc or STranslate.
