# Spec: sdich MVP

## Goal
A Rust desktop app for Omarchy and Hyprland that translates the selected text in a popup at the cursor, can replace the selection, has a window for typing, translates a screen region, and manages translation providers with a pool of API keys per provider.

## Scope

**In: six features**

1. **Translate selection.** A Hyprland bind runs `sdich selection`; a popup at the cursor shows the translation.
2. **Replace selection.** `sdich replace` pastes the translation over the selection, with checks before the paste.
3. **Input window.** `sdich input` opens a window to type or paste text and translate it.
4. **Screen region.** `sdich ocr` lets the user drag a region; the app reads the text in it and translates it.
5. **Providers.** A settings screen with keys found on the machine, a link to each provider's key page, a paste box, a test button and a key pool per provider.
6. **Omarchy theme.** Colours come from the current Omarchy theme and change with it.

Around them: a daemon with a CLI (`--json` on every command), automatic direction (text already in the target language goes to the second language), and `sdich setup hyprland`.

**Out of this MVP**

- Windows and macOS builds. The platform code sits behind a trait; nothing is claimed until it runs on a real machine.
- Backlog, in this order: grammar fix with explanations, rewrite by tone, word lookup with IPA; vocabulary notebook with Anki and Obsidian export; glossary; a bar widget for the Omarchy shell; two providers side by side; history search; key capture from the clipboard after visiting a key page; tray icon.
- Translating without a hotkey (a floating button on every selection).
- A Vietnamese interface. The MVP's own labels are English; it translates to and from any language the provider supports.
- OAuth logins of AI subscriptions.
- Publishing: no GitHub repo, crate or AUR package is created by this work item.

**Provider presets in the MVP**

| Provider | Kind | Key page |
|---|---|---|
| Google (web endpoint) | keyless | none |
| DeepL Free | API key | `https://www.deepl.com/your-account/keys` |
| Groq | OpenAI-compatible | `https://console.groq.com/keys` |
| OpenRouter | OpenAI-compatible | `https://openrouter.ai/settings/keys` |
| Gemini | OpenAI-compatible | `https://aistudio.google.com/apikey` |
| Cerebras | OpenAI-compatible | `https://cloud.cerebras.ai/` |
| Mistral | OpenAI-compatible | `https://console.mistral.ai/api-keys` |
| GitHub Models | OpenAI-compatible | `https://github.com/settings/personal-access-tokens` |
| Custom | OpenAI-compatible, any base URL (Ollama, LM Studio, a local router) | none |

## Acceptance criteria

The test scripts and test targets named below do not exist yet; the build creates them. The tools they call were checked on the target machine: `hyprctl layers -j` (reports `namespace`, `x`, `y`, `w`, `h`), `hyprctl activewindow -j`, `hyprctl cursorpos`, `hyprctl dispatch 'hl.dsp.cursor.move(…)'`, `wl-paste`, `wl-copy`, `wtype`, `grim`, `slurp`, `tesseract`, `yad`, `secret-tool`, `cargo clippy`, `cargo fmt`.

"Mock provider" means a local HTTP server started by the test. No criterion needs a real key or the network.

| ID | Criterion | Judge |
|---|---|---|
| AC-1 | With text selected in a fixture window and the daemon running, `sdich selection` shows a layer-shell surface with namespace `sdich-popup` that contains the mock translation | `tests/e2e/selection.sh`: reads `hyprctl layers -j` and `sdich status --json` |
| AC-2 | The popup never takes keyboard focus: the active window address is the same before the command and while the popup is open | `tests/e2e/selection.sh`: compares `hyprctl activewindow -j` |
| AC-3 | The popup's top-left corner is within 24 px of the pointer and the whole popup is inside the monitor, also when the pointer is 10 px from the right and bottom edges | `tests/e2e/placement.sh`: moves the pointer with `hyprctl dispatch 'hl.dsp.cursor.move({ x = …, y = … })'`, compares `hyprctl layers -j` with `hyprctl monitors -j` |
| AC-4 | With the daemon running and a mock provider with no delay, the popup surface exists within 300 ms of the command, median of 20 runs | `tests/e2e/latency.sh` prints the median and exits non-zero above 300 |
| AC-5 | The popup closes through its close button, through the same hotkey pressed again, and when a new translation starts | `tests/e2e/selection.sh` for the hotkey and the new translation; a person for the button |
| AC-6 | Text detected as the target language is translated to the second language; other text goes to the target language | `cargo test -p sdich-core direction` |
| AC-7 | `sdich replace` on a selection in an editable GTK text field replaces exactly the selected text with the mock translation, sends no Enter key, and leaves the clipboard text as it was before | `tests/e2e/replace.sh` with a `yad --text-info --editable` fixture, `wtype` and `wl-paste` |
| AC-8 | If the active window changes between the command and the provider's answer, nothing is pasted and the popup shows the translation instead | `tests/e2e/replace.sh`: mock delay of 2 s, focus moved during the delay, fixture text unchanged |
| AC-9 | In terminal windows (default class list: kitty, ghostty, alacritty, foot) `replace` does not paste and shows the popup | `tests/e2e/replace.sh` with a kitty window |
| AC-10 | `sdich input` opens a window; text typed in it is translated after a pause in typing, and the result can be copied with one click | `tests/e2e/input.sh` types with `wtype` and reads `wl-paste`; a person views the window |
| AC-11 | Vietnamese typed with fcitx Telex in the input window composes correctly: `tieengs Vieetj` shows `tiếng Việt` | The author types it |
| AC-12 | `sdich ocr --image fixtures/ocr/en-paragraph.png --json` returns text whose character error rate against `fixtures/ocr/en-paragraph.txt` is at most 5%, and its translation | `cargo test -p sdich-core ocr` |
| AC-13 | `sdich ocr` without `--image` lets the user drag a region and shows the popup with the recognised text and the translation | The author runs it on an English web page |
| AC-14 | When the language pack for the chosen source language is missing, the error names the missing pack and the package to install | `cargo test -p sdich-core ocr_missing_pack` |
| AC-15 | `sdich providers detect --json`, run against a fixture home directory with fake keys in env files and tool configs, lists each key with provider, source path and only its last 4 characters. Nothing is stored until `providers import` is run for that key | `cargo test -p sdich-core detect` asserts no full fake key in stdout, stderr or the log directory |
| AC-16 | Every preset with a key page has an `https` URL equal to the table above, and the settings screen opens it in the default browser | `cargo test -p sdich-core presets`; a person clicks one |
| AC-17 | Testing a key sends one request and reports one of: valid, invalid key, rate limited, unreachable; each with the HTTP status | `cargo test -p sdich-core key_test` against mock answers 200, 401, 429 and a closed port |
| AC-18 | With keys A and B in one provider's pool, when A gets 429 the request is repeated with B and the user gets one translation. A is skipped until its `Retry-After` time, or 60 s when the header is absent | `cargo test -p sdich-core pool` |
| AC-19 | When every key of a provider is cooling down, the next provider in the chain answers; when the chain is exhausted, the error lists each provider with its reason | `cargo test -p sdich-core chain` |
| AC-20 | Keys are stored in the OS keyring. No key appears in the config directory, the log directory or the output of any `--json` command | `tests/e2e/secrets.sh`: stores a fake key, checks `secret-tool search service sdich`, greps the directories for the key and expects 0 matches |
| AC-21 | Without a keyring the app keeps keys for the running session only and says so on the providers screen | `cargo test -p sdich-core keyring_absent` |
| AC-22 | Logs contain no selection text and no translation text | `tests/e2e/secrets.sh`: translates a sentinel string, greps the log directory, expects 0 matches |
| AC-23 | `sdich theme --json` prints the palette from the theme's `colors.toml`. After the file changes, an open window uses the new colours within 2 s without a restart | `tests/e2e/theme.sh` with a fixture theme directory given by `SDICH_THEME_DIR`; the author switches the real theme once |
| AC-24 | Without an Omarchy theme directory, or when a colour key is missing from `colors.toml`, the app starts and uses its built-in dark palette for what is missing | `cargo test -p sdich-core theme_fallback` |
| AC-25 | `sdich setup hyprland` prints the bind lines and the layer rule in Hyprland's Lua syntax. With `--write` it creates `~/.config/hypr/sdich.lua` and prints the one `require` line to add; it edits no existing file | `cargo test -p sdich-cli setup` with a fixture config directory |
| AC-26 | A first run with no key configured translates through the keyless provider | `cargo test -p sdich-core keyless` against a mock of that endpoint; the author runs one real translation |
| AC-27 | `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` exit 0 | The three commands |
| AC-28 | Every logo, icon and character of the app contains the apricot blossom | The author views the icon and the settings header |

## Risks and constraints

- **Name.** `sdich` was free on crates.io on 2026-12-26. It is not reserved until something is published, and this work item publishes nothing.
- **GPUI is not proven here.** Popup position, focus behaviour, fcitx input and build size on this machine are unknown until the proof slice runs. Fallback: Slint with a layer-shell backend. That fallback changes no criterion, only the plan.
- **Disk.** 16 GB free on `/`. The build stops and reports if free space falls below 6 GB.
- **Paste safety.** Replacement goes through the clipboard and a synthetic paste. AC-8 and AC-9 exist because a paste into the wrong window or a shell cannot be undone.
- **Keyless Google endpoint.** It is unofficial and can change or block without notice. It is a convenience default, and the provider chain covers its failure.
- **Other people's keys.** Detection reads files in the user's home directory. It shows the last 4 characters only and imports nothing without a click.
- **Free tiers change.** The app shows no fixed quota numbers.
- **Privacy.** Selected text is sent to the chosen provider only after the user presses a hotkey.
- **Licences.** GPUI and GPUI Kit are Apache-2.0. The project licence is MIT, like the author's other public repositories. No code is taken from Foxtran (no licence) or Winc (GPL-3.0).
- **OCR languages.** Only English is installed on the target machine. Vietnamese as a source needs the `tesseract-data-vie` package.

## Open questions

None. Suggested default binds, all free in the current Hyprland config: `SUPER + D` translate selection, `SUPER + ALT + D` replace, `SUPER + Y` input window, `SUPER + ALT + T` screen region. They can be changed in the generated file.
