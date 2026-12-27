# Spec: foxtran parity

## Goal
A person who knows Foxtran 0.4.15 finds each of its features in sdich, in the form that fits Hyprland. sdich keeps what Foxtran lacks: the key pool, the provider chain, screen regions, the typing window and the Omarchy theme.

## Scope

The list comes from Foxtran's source at `0adc614` (2026-12-25), not only from its README. Foxtran has no licence, so it is a reference for behaviour. No code, prompt, icon or text is copied from it.

**Already in sdich:** reading popup, replace with a check of window and selection, clipboard restored after a paste, hotkeys that work with the icon off, one icon beside a selection, Google without a key, OpenAI-compatible providers with a base URL, model list, connection test, keys in the OS keyring, dark and light through the Omarchy theme, start with the session, a window that can be closed while sdich keeps running, no selected text in the log.

**In: what is missing**

1. **Two icons.** Beside a selection: *read* (opens the popup) and *replace* (pastes the translation over the selection). Each has its own switch and a tooltip with its hotkey. The replace icon turns while it works. Terminals show only the read icon.
2. **Smart editing.** With an AI provider, replace can also edit. Three styles: translate and proofread, translate and rewrite, translate into a paragraph. Five tones: natural, professional, friendly, formal, concise. Each style has a prompt that can be edited and reset. `sdich smart` turns it on and off, with a hotkey. Off by default.
3. **Replace into.** The language for replace, separate from the reading language. "Automatic" is today's rule and stays the default. With a fixed language, smart editing corrects text that is already in it and does not translate it away.
4. **Popup.** The original text above the translation, a language list, a pin and a retry button. A language picked there counts for that text only; the last three stay at the top of the list. A pinned popup ignores clicks outside, and the next translation appears in it.
5. **Languages.** All 61 that Foxtran offers, instead of 13.
6. **AI format switches.** Keep line breaks, links and code. All on, which is what sdich asks for today.
7. **Providers.** Presets for OpenAI, DeepSeek, Ollama and LM Studio.
8. **Fast fallback.** Google gets a second address. A provider that cannot be reached, times out or answers with a server error rests for 60 s, so the next one is asked at once. The popup names the provider that was skipped.
9. **Interface in Vietnamese and English.** The first start follows the system language.
10. **Hotkeys in the app.** Pick modifiers and a key per action. A key that another program uses is refused, with the name of that action.
11. **Appearance.** Theme: Omarchy, light or dark. Icon size: 28, 34 or 40 px. Motion effects on or off.
12. **Tray and notifications.** A tray icon with Open, Smart editing, Settings and Quit. Notifications can be turned off.
13. **Start with the session** as a switch, and an **About** page with version, author, licence and privacy.

The Settings tab gets a side list: General, Translation, Smart editing, Hotkeys, Appearance, About.

**Different from Foxtran on purpose**

- The popup translates at once. Foxtran waits for a click on "Translate".
- The popup cannot be dragged. GPUI sets the position of such a surface only when it opens. "Open in window" gives a window that can be moved.
- No switches for "start minimized" and "minimize to tray": sdich never opens a window at the start, and closing the window never stops it.
- No copy fallback for apps that hide their selection. That is a Windows problem; here the primary selection is used.

**Out:** word lookup, history, a "hide in this app" action on the icon, speech, Windows and macOS builds, an installer, publishing.

## Acceptance criteria

New scripts are marked with *. They use the mock provider of `tests/e2e/mock.py`, no real key and no network.

| ID | Criterion | Judge |
|---|---|---|
| AC-1 | A mouse selection opens both icons side by side, whole on the screen, and the window keeps the focus. Each switch hides its own icon. With both off no watcher runs and the hotkeys still work | `tests/e2e/icon.sh` |
| AC-2 | A click on the replace icon replaces exactly the selected text, sends no Enter and leaves the clipboard as it was. The popup then says "Replaced" with a Copy button and closes after 3 s | `tests/e2e/icon.sh` |
| AC-3 | In a terminal only the read icon shows | `tests/e2e/icon.sh` |
| AC-4 | With smart editing on, the request of a replace holds the prompt of the chosen style, the tone and the language. Reading never uses it | `tests/e2e/smart.sh`* |
| AC-5 | Smart editing never sends text to Google or DeepL. When no AI provider answers, nothing is pasted, and the popup shows the plain translation and says why | `tests/e2e/smart.sh`* |
| AC-6 | An edited prompt is kept per style, survives a restart, and "Reset" brings the default back | `tests/e2e/smart.sh`* |
| AC-7 | With "Replace into" English, English text with mistakes comes back as corrected English. With smart editing off, the popup says the text is already in English and nothing is pasted | `tests/e2e/smart.sh`* |
| AC-8 | Eight fixed sentences, run through the three styles with a real AI provider, read well and keep names, numbers and links | The author reads the output |
| AC-9 | The popup shows the original text. A language picked in it translates the same text again, and Settings stay the same | `tests/e2e/popup.sh`* |
| AC-10 | A pinned popup stays after a click outside, and the next translation appears in it | `tests/e2e/popup.sh`* |
| AC-11 | After a failure "Retry" asks every provider again, also the resting ones | `tests/e2e/popup.sh`* |
| AC-12 | After a connection failure, a timeout or a 5xx answer the next translation does not ask that provider for 60 s, and the popup names it. When all providers rest for that reason, they are asked anyway | `cargo test -p sdich-core rest` |
| AC-13 | When Google's first address answers 429, 403 or 5xx, the second one is asked before the next provider | `cargo test -p sdich-core google` |
| AC-14 | All 61 languages can be chosen, each with a Google code. A language that DeepL lacks goes to the next provider | `cargo test -p sdich-core languages` |
| AC-15 | Each format switch that is off removes its rule from the AI request | `cargo test -p sdich-core format` |
| AC-16 | Every label, message and error has a Vietnamese and an English text. The switch works without a restart, and no label is cut off in either language | `cargo test -p sdich-app labels`; the author views both |
| AC-17 | A new hotkey works without a login. Only the key in its own line of `sdich.lua` changes; every other byte stays. A key in use is refused with the name of the action | `tests/e2e/hotkeys.sh`* on a copy; `hyprctl binds -j` |
| AC-18 | Theme, icon size and motion take effect without a restart. With motion off nothing moves | `tests/e2e/settings.sh`; the author views it |
| AC-19 | The tray icon is registered while the daemon runs, its menu works, and it goes away with the daemon. Without a tray sdich starts normally | `tests/e2e/tray.sh`*: `busctl --user get-property org.kde.StatusNotifierWatcher /StatusNotifierWatcher org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems` |
| AC-20 | With "Start with the session" off, `sdich start --session` starts nothing, and a hotkey still starts the daemon | `tests/e2e/lifecycle.sh` |
| AC-21 | A `config.toml` of the current version loads and keeps its behaviour, apart from the new replace icon | `cargo test -p sdich-core config` |
| AC-22 | Idle with both icons on, the daemon and the watcher use 0 CPU ticks in 8 s | `tests/e2e/icon.sh` |
| AC-23 | No prompt, selected text, translation or key is in the log or in `--json` output of settings | `tests/e2e/secrets.sh` |
| AC-24 | The criteria of the two earlier work items still pass, apart from the ones changed here | all scripts in `tests/e2e/`; `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` |

## Risks and constraints

- **Replace on text that cannot be edited.** Wayland does not tell whether a selection is editable. On a web page the paste goes nowhere, and a few pages react to a paste. The window and selection checks stay, and the popup keeps the translation for 3 s so that it is not lost.
- **Smart editing changes text for real.** An AI can change the meaning. It is off by default, the popup and the tray show when it is on, and Ctrl+Z in the app brings the old text back.
- **Paragraph style adds content.** Like in Foxtran, it writes new text around the topic. The label says so.
- **AI is slower and may cost money.** In the log of 2026-12-26 the median was 438 ms for Google (21 answers) and 2.1 s for 9Router (2 answers). sdich uses the providers the author has turned on and nothing else.
- **The first failure still costs its time.** 9Router took 10.9 s to fail once. The rest rule saves every request after that one, not that one.
- **Hotkeys write to a file the user may have edited.** sdich changes only the key text in a line it recognises, writes through a temporary file, and shows other lines as "edited by hand". The hotkey of smart editing is one added line.
- **Google's second address** is as unofficial as the first. Both answered HTTP 200 on 2026-12-26.
- **One new dependency:** `ksni` 0.4.0 for the tray (Unlicense). Notifications use `notify-send`, which is installed.
- **`config.toml` gets new fields.** An older sdich ignores them and drops them when it saves.

## Plan

Each step ends with its own checks. The first is the riskiest.

- [x] Smart editing in the core and as `sdich smart`: prompts, tones, "Replace into", AI-only chain (`core/src/smart.rs`, `translator.rs`, `provider.rs`, `config.rs`). Then AC-8 with the author before any screen is built. Fallback when a style reads badly: ship without that style
- [x] Rest rule, second Google address, languages, format switches, presets (`core/src/pool.rs`, `provider.rs`, `lang.rs`)
- [x] Vietnamese and English texts (`app/src/text.rs`), so that later screens use them from the start
- [x] Popup: original text, language list, pin, retry, skipped provider, "Replaced" (`app/src/popup.rs`, `daemon.rs`)
- [x] Two icons with size, tooltip and busy state (`app/src/icon.rs`, `daemon.rs`)
- [x] One picture each of the popup, the icons and one settings page for the author
- [x] Settings pages, hotkeys, appearance, session switch, About (`app/src/settings/`, `platform/src/hyprland.rs`, `cli/src/setup.rs`)
- [x] Tray and notifications (`app/src/tray.rs`)
- [ ] README, all checks, independent review

## Open questions
None. The author decides on the defaults with this spec: replace icon on, smart editing off, "Replace into" automatic, `SUPER + ALT + E` for smart editing (free on 2026-12-26).
