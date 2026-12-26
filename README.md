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

With the mouse alone: select text, then click the small icon that appears beside the pointer. It
leaves after 4 seconds. Nothing is sent before the click.

Text in Vietnamese goes to English and everything else goes to Vietnamese. `sdich settings` changes
the languages, turns the icon off or hides it in some apps, and picks the languages for pictures.

## Install

You need Rust, `wl-clipboard`, and for screen regions `grim`, `slurp`, `tesseract` and a language
pack such as `tesseract-data-eng`.

```bash
cargo build --release --locked
install -Dm755 target/release/sdich target/release/sdich-daemon -t ~/.local/bin
install -Dm644 assets/sdich.desktop -t ~/.local/share/applications
install -Dm644 assets/sdich.svg -t ~/.local/share/icons/hicolor/scalable/apps
sdich setup hyprland --write
```

The last command creates `~/.config/hypr/sdich.lua` with the key binds and prints the one line to
add to `hyprland.lua`. It changes no existing file.

## Providers

Google answers first and needs no key. It is a public web endpoint without a guarantee, so add a
provider of your own for daily use: DeepL Free, Groq, OpenRouter, Gemini, Cerebras, Mistral, or any
server that speaks the OpenAI API, such as Ollama.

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
asks, and the next key answers. When all keys of a provider rest, the next provider answers.

## Privacy

- The selected text goes to the provider that answers, and to no one else.
- While the icon is on, sdich reads each new selection to decide whether to show it. The text stays
  in memory until you click. Text that an app marks as sensitive gets no icon.
- Keys are stored in the system keyring. Every screen and command shows only the last 4 characters.
- `~/.local/state/sdich/sdich.log` holds times, providers and lengths. It never holds text.
- `replace` never pastes into a terminal, never presses Enter, and pastes nothing when the window
  or the selection changed while it waited.

## Limits

- Hyprland only. The core and the command line build without a desktop; macOS and Windows windows
  are planned.
- The icon opens beside the pointer, so it can be far from text that was selected with the keyboard.
- Apps that do not offer the Wayland primary selection cannot be read. Use `sdich ocr` there.

## Development

```bash
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
for test in selection placement latency replace input buttons theme region secrets lifecycle \
  icon models settings click-outside; do
  tests/e2e/$test.sh
done
tests/e2e/providers.py
```

The end-to-end tests drive the live desktop on workspace 95 and need `yad`, `wtype`, `jq`,
`kitty`, `socat` and `hypruse`. `providers.py` opens no window. Do not use the computer while they run.
