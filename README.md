<img src="assets/sdich.svg" width="72" alt="The letter s over an apricot blossom">

# sdich

Select text anywhere, press a key, read the translation next to the pointer. Written in Rust with
GPUI. It runs on Hyprland, takes its colours from the Omarchy theme and works without an API key.

The name is S plus *dịch*, Vietnamese for "translate".

| Key | Command | What it does |
| --- | --- | --- |
| Super D | `sdich selection` | Translates the selected text in a popup. Press again or click outside to close it. |
| Super Alt D | `sdich replace` | Replaces the selected text with its translation. |
| Super Y | `sdich input` | Opens a window to type or paste text in. |
| Super Alt T | `sdich ocr` | Reads the text in a screen region and translates it. |
| Super Alt E | `sdich smart` | Turns smart editing on or off. |

With the mouse alone: select text, then click one of the two small icons that appear beside the
pointer. The first opens the popup, the second replaces the selected text. They leave after
4 seconds. Nothing is sent before the click. In a terminal only the first one shows.

The popup shows the original text above the translation. A language picked in it counts for that
text only. A pinned popup stays open and takes the next translation.

Text in Vietnamese goes to English and everything else goes to Vietnamese. 61 languages can be
chosen, and replacing can have a language of its own.

## Smart editing

With an AI provider, replacing can also edit the text: correct it, rewrite it, or write a paragraph
about it, in one of five tones. Each style has a prompt that you can change. It is off at first.
Reading never uses it, and it never sends text to Google or DeepL. When no AI provider answers,
nothing is pasted and the popup shows a plain translation.

An AI can change what a text means, so read the result before you send it. Ctrl Z in the app brings
the old text back. The paragraph style adds content on purpose.

## Settings

`sdich settings`, or the tray icon, opens them. Every change is saved at once.

- **Hotkeys:** a new key works at once. sdich changes only that key in `~/.config/hypr/sdich.lua`
  and refuses one that another action uses. Keys written in another way are shown and left alone.
- **Appearance:** Vietnamese or English, the colours of Omarchy, light or dark, the size of the
  icons, and motion effects.
- **General:** the icons and the apps without them, the languages in pictures, the start with the
  session, and notifications.

## Install

You need Rust and `wl-clipboard`. Notifications need `notify-send`. Screen regions need `grim`,
`slurp`, `tesseract` and a language pack such as `tesseract-data-eng`.

```bash
cargo build --release --locked
install -Dm755 target/release/sdich target/release/sdich-daemon -t ~/.local/bin
install -Dm644 assets/sdich.desktop -t ~/.local/share/applications
install -Dm644 assets/sdich.svg -t ~/.local/share/icons/hicolor/scalable/apps
sdich setup hyprland --write
```

The last command creates `~/.config/hypr/sdich.lua` with the key binds and prints the one line to
add to `hyprland.lua`. It changes no existing file. A `sdich.lua` from before smart editing keeps
working. To get everything of the new one, compare it with `sdich setup hyprland`.

## Providers

Google answers first and needs no key. It is a public web endpoint without a guarantee, so add a
provider of your own for daily use: DeepL Free, Groq, OpenRouter, Gemini, Cerebras, Mistral, OpenAI,
DeepSeek, Ollama, LM Studio, or any server that speaks the OpenAI API.

Routers that collect many providers behind one address work too: 9Router, OmniRoute, FreeLLMAPI,
LiteLLM, CLIProxyAPI and New API. sdich expects them at their usual local address, and **Set up**
changes it. Paste the key that the router created. OmniRoute and FreeLLMAPI pick the model
themselves (`auto`). For the others sdich picks a model with "free" in its name, never another one,
because a router can sit in front of a paid account.

**Set up** also lists the models of a provider that has a key. "Automatic" shows the model that sdich
picks, and any other model in the list can be chosen instead, also a paid one.

```bash
sdich providers                 # opens the window, with a link to each key page
sdich providers detect          # lists keys you already have, stores nothing
sdich providers import groq:x9Qa
sdich providers test groq
```

Each provider holds a pool of keys. A key that gets a rate limit rests for the time the server
asks, and the next key answers. When all keys of a provider rest, the next provider answers. A
provider that cannot be reached or has a server error rests for 60 seconds, and the popup names it.

## Privacy

- The selected text goes to the provider that answers, and to no one else.
- While an icon is on, sdich reads each new selection to decide whether to show one. The text stays
  in memory until you click. Text that an app marks as sensitive gets no icon.
- Keys are stored in the system keyring. Every screen and command shows only the last 4 characters.
- `~/.local/state/sdich/sdich.log` holds times, providers and lengths. It never holds text.
- `replace` never pastes into a terminal, never presses Enter, and pastes nothing when the window
  or the selection changed while it waited.

## Limits

- Hyprland only. The core and the command line build without a desktop; macOS and Windows windows
  are planned.
- The icons open beside the pointer, so they can be far from text that was selected with the keyboard.
- Wayland does not tell whether a text can be edited. Replacing text on a web page changes nothing,
  and the popup keeps the translation for 3 seconds with a Copy button.
- With a fixed "Replace into" language, a sentence that is already in it can still go to the provider
  when sdich is not sure of the language. An unchanged answer is not pasted, a changed one is.
- The tray icon needs a bar with a tray, such as Waybar or Quickshell.
- Apps that do not offer the Wayland primary selection cannot be read. Use `sdich ocr` there.

## Development

```bash
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
tests/e2e/nested.sh             # all desktop tests, or: tests/e2e/nested.sh icon popup
tests/e2e/providers.py
```

`nested.sh` runs the tests in a Hyprland of their own, in a window on workspace 95, so the desktop
stays free. Do not open workspace 95 while they run, or the real pointer makes tests fail. Only the
tray icon of `tray` shows in the real bar. The tests need `yad`, `wtype`, `jq`, `kitty`, `socat`,
`grim` and `hypruse`. `providers.py` opens no window. A single script run without `nested.sh` drives
the live desktop.

## Thanks

sdich learned from these projects. Thank you to the people who made them.

- [Foxtran](https://github.com/adfoxtheme/foxtran) is the Windows app that started the idea. The two
  icons beside a selection, replacing text in place, and smart editing with styles and tones follow
  what it does. sdich is written from scratch and has no code, prompt, icon or text of Foxtran.
- [Pot](https://github.com/pot-app/pot-desktop) wrote down what a translator cannot do by itself on
  Wayland. That is why the hotkeys of sdich are Hyprland binds that call a command.
- [Crow Translate](https://github.com/crow-translate/crow-translate) is another translator we looked at
  before starting. Pot and Crow Translate are both archived now.

It is built on [GPUI](https://github.com/zed-industries/gpui) and
[GPUI Kit](https://github.com/longbridge/gpui-kit) for the windows,
[whatlang](https://github.com/greyblake/whatlang-rs) for telling languages apart,
[keyring](https://github.com/open-source-cooperative/keyring-rs) for the keys and
[ksni](https://github.com/iovxw/ksni) for the tray icon.

## Licence

[MIT](LICENSE)
