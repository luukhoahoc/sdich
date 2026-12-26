# Brief: sdich MVP

Name: **sdich** (S + dịch), see "Name" at the end. All facts below were checked on 2026-12-26 unless a line says otherwise.

## Problem
On a Wayland desktop there is no maintained app that translates the text you just selected and shows the result next to the cursor.

- `pot-app/pot-desktop` (19.3k stars, Tauri) is archived; last push 2026-07-04. Its Wayland page says in-app hotkeys do not work, the cursor position cannot be read, and screenshots break on Hyprland.
- `crow-translate/crow-translate` is archived.
- `adfoxtheme/foxtran`, the app that started this idea, is Windows only: 159,843 bytes of C# and 2,975 bytes of Rust, created 2026-12-24, no licence. It is a reference for behaviour, not for code.
- Every tool above makes the user find an API key alone. None looks at the keys already on the machine, and none keeps several keys per provider to ride out a rate limit.

What the target machine already offers (Omarchy 4, Hyprland):

- A background process can read the primary selection: `wl-paste --primary` returned 20 bytes with no window focused.
- `hyprctl cursorpos` returns the pointer position in global coordinates (the only monitor sits at x=1920, so the popup must subtract the monitor origin).
- `grim`, `slurp`, `tesseract` and `wtype` are installed. Tesseract has only the `eng` and `osd` language packs.
- Omarchy already has a paste dispatcher that picks the right shortcut for terminals and other windows: `hyprctl dispatch 'o.universal_paste'`.
- A Secret Service (`org.freedesktop.secrets`) is on the session bus.
- Reusable keys exist: one agent env file defines `GROQ_API_KEY` and `GOOGLE_API_KEY`, and a providers YAML lists two OpenAI-compatible endpoints, one of them on localhost. No Ollama or LM Studio is listening.
- The Omarchy palette is `~/.config/omarchy/current/theme/colors.toml` (`mode` plus 25 to 27 colour keys, depending on the theme; three themes checked), and `~/.config/omarchy/hooks/theme-set.d/` runs on every theme change.

## Audience
First user: the author, on Omarchy 4 with Hyprland, typing Vietnamese through fcitx, reading and writing English every day.

Then: other Omarchy and Hyprland users, installed from a GitHub release. Windows and macOS users come in a later work item; this MVP makes no claim for them.

## Outcome
With one key press the selected text is translated in a small popup at the cursor, and the app the user was working in keeps keyboard focus. A second key replaces the selection with the translation. A third opens a window to type and translate. A fourth translates a region of the screen.

A new user gets a working translation without pasting anything: either through the keyless Google web endpoint, or by accepting a key the app found on the machine. Adding more keys takes one click to the provider's key page and one paste.

The app follows the current Omarchy theme and changes with it.

## Direction
**Chosen**

- **Language and UI:** Rust, with GPUI 0.3.0 (Apache-2.0, on crates.io since 2026-12-09) and GPUI Kit 1.1.0 for inputs, lists and theming. GPUI draws on the GPU, which the author asked for because the GPU on this machine is idle more often than the CPU. GPUI's Wayland backend already has what the popup needs: `WindowKind::LayerShell` with `KeyboardInteractivity::None`, margins from the anchored edges, and `zwp_text_input_v3` for input methods.
- **Shape:** one Cargo workspace. `core` (providers, key pool, language detection, cache), a daemon with a CLI in front of it, the UI, and one platform module per OS behind a trait. Hyprland binds call the CLI, so the app needs no global-shortcut protocol.
- **Order:** Hyprland first, because it can be tested here. Windows and macOS after the MVP.
- **Providers:** a keyless default (Google web endpoint, which answered HTTP 200 with a Vietnamese translation today), DeepL Free, and any OpenAI-compatible endpoint with presets for Groq, OpenRouter (18 of 490 models are priced at zero), Gemini, Cerebras, Mistral and GitHub Models, plus local endpoints such as Ollama. Keys are API keys only.
- **Brand:** the yellow apricot blossom (hoa mai) is part of every mark, with the letter S drawn from its branch.

**Rejected**

- **CPUI** (the toolkit behind the Winc editor, Apache-2.0, 0.4.3): its repository has no layer-shell code and its Linux global shortcuts are X11 only. It also renders on the CPU, the opposite of what was asked.
- **iced:** the last release, 0.14.0, is from 2025-12-07, and the layer-shell binding is changing crates. A 2026 survey of Rust GUI libraries marks it down for input-method support.
- **Tauri with a web UI:** it is the stack pot-desktop was built on when it hit the Wayland limits listed above.
- **Slint:** not tested. It stays the fallback if the GPUI proof fails.
- **Reusing OAuth sessions of AI subscriptions** (coding-agent logins): this risks the user's account and breaks provider terms.
- **MyMemory as a keyless provider:** its one test call translated "Good morning, how are you?" as "Sao rồi?".
- **The Microsoft Edge keyless endpoint:** its token URL returned 404.

**Not verified yet**

- GPUI on this machine: nothing has been compiled. The survey measured 5.7 GB of build output for a hello-world; the disk has 16 GB free.
- Free-tier limits of each provider. The app does not print limits it cannot confirm; it shows what the provider answers.
- The Gemini OpenAI-compatible base URL (the guessed path returned 404).
- Trademarks and domains for the name.

## Name
`sdich` is S (the author's nickname) plus "dịch", Vietnamese for translate. Checked on 2026-12-26: the crate name is free on crates.io and GitHub has five repositories with that name, all at zero stars. The first working name was dropped because `STranslate/STranslate` (9,012 stars, WPF translation and OCR) already uses it for the same job.
