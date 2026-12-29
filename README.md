<div align="center">

<img src="assets/sdich.svg" width="112" alt="The letter s beside an apricot blossom">

# sdich

**Read it in your language. Answer in theirs. Stay in the app you are in.**

A translator for Hyprland that lives next to your pointer.<br>
Written in Rust with GPUI, coloured by your Omarchy theme, and ready without an API key.

[Install](#install) · [Keys](#keys) · [Smart editing](#smart-editing) · [Providers](#providers) · [Privacy](#privacy)

<img src="assets/demo.webp" width="840" alt="An English paragraph is selected and its Vietnamese translation opens beside the pointer. Then a Vietnamese chat reply is selected and turns into English in place.">

<sub>An animated film. The popups and icons are captures of the real app, with real answers from Google.</sub>

The name is S plus *dịch*, Vietnamese for "translate".

</div>

## What it does

- **Read.** Select text and press Super D, or click the small icon beside the pointer. The translation
  opens right there, and your window keeps the keyboard.
- **Write.** Type in your own language, select it, press Super Alt D. The translation takes its place.
- **Point at pictures.** Super Alt T reads the text in any part of the screen and translates it.
- **Polish.** Smart editing lets an AI fix, rewrite or extend what you wrote while it translates.
- **Keep going.** When a key hits its limit, the next key answers, then the next provider.

The popup is on screen about 30 ms after the command on the author's machine, and 40 to 80 ms while
the machine is busy (medians of 20 runs, without the time of the provider). The idle daemon used no measurable CPU time in 8 seconds.

## Keys

| Key | What it does | Command |
| --- | --- | --- |
| <kbd>Super</kbd>&nbsp;<kbd>D</kbd> | Translate the selected text in a popup | `sdich selection` |
| <kbd>Super</kbd>&nbsp;<kbd>Alt</kbd>&nbsp;<kbd>D</kbd> | Replace the selected text with its translation | `sdich replace` |
| <kbd>Super</kbd>&nbsp;<kbd>Y</kbd> | Open a window to type or paste text in | `sdich input` |
| <kbd>Super</kbd>&nbsp;<kbd>Alt</kbd>&nbsp;<kbd>T</kbd> | Translate a region of the screen | `sdich ocr` |
| <kbd>Super</kbd>&nbsp;<kbd>Alt</kbd>&nbsp;<kbd>E</kbd> | Turn smart editing on or off | `sdich smart` |

Press Super D again, or click outside the popup, to close it.

With the mouse alone, select text and click one of the two icons that appear beside the pointer. The
first opens the popup, the second replaces the text. They leave after 4 seconds, and nothing is sent
before the click. In a terminal only the first one shows.

Vietnamese goes to English and everything else goes to Vietnamese. Choose any of 61 languages instead,
and another one for replacing. A language picked in the popup counts for that text only, and so does
a provider: click its name at the top to ask another one. A pinned popup stays open and takes the
next translation.

## Smart editing

You write it the way you would say it:

> tui gửi file cho bạn mai nha, hnay hơi bận

sdich pastes it the way you would want to send it:

> I’ll send you the file tomorrow, okay? I’m a bit busy today.

It mends rough English and mixed text too:

| You wrote | It became |
| --- | --- |
| i has finish the report yesterday but forgot send to you, sorry for late | I finished the report yesterday but forgot to send it to you. Sorry for the delay. |
| Bản build 2.3.1 bị lỗi khi login, em revert về 2.3.0 rồi, mọi người pull lại giúp em | Build 2.3.1 had a login issue, so I’ve reverted to 2.3.0. Please pull the latest changes. |

These are real answers of an AI model, with English as the language to replace into. The
[full list](docs/work/foxtran-parity/evidence/smart-samples.txt) is in the repository.

Pick one of three styles (correct, rewrite, or write a paragraph) and one of five tones, and change the
prompt of each style if you like. It is off at first and needs an AI provider. Reading never uses it, and
it never sends text to Google or DeepL. When no AI provider answers, nothing is pasted and the popup
shows a plain translation.

> [!NOTE]
> An AI can change what a text means, so read the result before you send it. Ctrl Z in the app brings
> the old text back. The paragraph style adds content on purpose.

## Install

### Let your agent do it

Paste this into Claude Code, Codex, OpenCode or any other agent that can run commands on your machine:

```text
Install sdich, a translator for Hyprland, from https://github.com/luukhoahoc/sdich

1. Read the README of the repository first. Stop and tell me if this is not a Hyprland session.
2. Check for the packages listed under "Ready-made" in the README, first the needed ones, then the
   extras. Show me what is missing and ask before you install any package.
3. Run the commands under "Ready-made". On a machine that is not x86_64, use "Build it yourself".
4. If ~/.config/hypr/sdich.lua existed before, keep it and show me how it differs from the output of
   `sdich setup hyprland`.
5. Look for binds of mine that already use Super+D, Super+Alt+D, Super+Y, Super+Alt+T or Super+Alt+E.
   Show me the conflicts and let me choose other keys.
6. Back up ~/.config/hypr/hyprland.lua, add the line that the setup command printed, reload Hyprland
   and check that `hyprctl configerrors` is empty.
7. Prove that it works: run `sdich start`, `sdich status` and `sdich translate "Good morning"`, and show
   me the output.

Never print an API key and never ask me to paste one into this chat. Google works without a key, and I
add keys myself with `sdich providers`.
```

Once it is installed, an agent can use sdich too. Every command takes `--json`:

```bash
sdich translate --json "Hẹn gặp bạn ngày mai"
```

### Windows 11, to try out

Version 0.2.0-beta.4 is the current one for Windows. Get the
[installer](https://github.com/luukhoahoc/sdich/releases/download/v0.2.0-beta.4/sdich-windows-x86_64-setup.exe)
or the [zip](https://github.com/luukhoahoc/sdich/releases/download/v0.2.0-beta.4/sdich-windows-x86_64.zip).
It is not signed yet, so Windows can show a warning: choose **More info**, then **Run anyway**.

Select text and press Ctrl Alt D to read it, or Ctrl Alt R to replace it. The settings change the keys.
[What is tested and what is missing](https://github.com/luukhoahoc/sdich/releases/tag/v0.2.0-beta.4)

### KDE Plasma 6, to try out

For Plasma 6.3 or newer on Wayland, tested on 6.8. On Arch:

```bash
sudo pacman -S --needed wl-clipboard libxkbcommon-x11 spectacle libnotify tesseract tesseract-data-eng
curl -fL https://github.com/luukhoahoc/sdich/releases/download/v0.2.0-beta.4/sdich-linux-x86_64.tar.gz |
  tar -xz -C ~/.local --strip-components=1
~/.local/bin/sdich start
```

That is all: sdich asks KDE for its hotkeys and starts with the session from then on. The keys are the
same as on Hyprland, except that **Super Shift D** reads a selection, because KDE shows the desktop with
Super D. When another program has one of the keys, it keeps it, and sdich tells you to pick another one in
the settings. After drawing a screen region, press Enter.

While a popup or the icons are open, sdich loads a small KWin effect that closes them on a click
outside. The two effects are `sdich` and `sdich-icon` in `~/.local/share/kwin/effects`.

### Ready-made

For Hyprland on x86_64. On Arch and Omarchy:

```bash
sudo pacman -S --needed wl-clipboard libxkbcommon-x11
curl -fL https://github.com/luukhoahoc/sdich/releases/latest/download/sdich-linux-x86_64.tar.gz |
  tar -xz -C ~/.local --strip-components=1
sdich setup hyprland --write
```

This puts the programs in `~/.local/bin`, which must be in your `PATH`. The last command creates
`~/.config/hypr/sdich.lua` with the key binds and prints the one line to add to `hyprland.lua`. It
changes no existing file. A `sdich.lua` from before smart editing keeps working. To get everything of
the new one, compare it with `sdich setup hyprland`.

Notifications need `libnotify`. Screen regions need `grim`, `slurp`, `tesseract` and a language pack
such as `tesseract-data-eng`.

To update, run the `curl` command again, then `sdich quit` and `sdich start`. Each
[release](https://github.com/luukhoahoc/sdich/releases) has a checksum, and
`gh attestation verify sdich-linux-x86_64.tar.gz -R luukhoahoc/sdich` proves that GitHub built the file
from this repository.

### Build it yourself

The first build takes several minutes.

```bash
sudo pacman -S --needed rust git wl-clipboard pkgconf fontconfig libxkbcommon-x11
git clone https://github.com/luukhoahoc/sdich && cd sdich
cargo build --release --locked
install -Dm755 target/release/sdich target/release/sdich-daemon -t ~/.local/bin
install -Dm644 assets/sdich.desktop -t ~/.local/share/applications
install -Dm644 assets/sdich.svg -t ~/.local/share/icons/hicolor/scalable/apps
sdich setup hyprland --write
```

## Settings

<img src="assets/hotkeys.png" width="640" alt="The hotkeys page of the settings, with a list for the modifier keys and one for the main key of each action">

`sdich settings` or the tray icon opens the settings. Every change is saved at once.

- **Hotkeys:** a new key works at once. On KDE they are in its System Settings too. On Hyprland sdich
  changes only that key in `~/.config/hypr/sdich.lua`
  and refuses one that another action uses. Keys written in another way are shown and left alone.
- **Appearance:** Vietnamese or English, the colours of Omarchy or KDE, light or dark, the size of the
  icons, and motion effects.
- **General:** the icons and the apps without them, the languages in pictures, the start with the
  session, and notifications.

## Providers

Google answers first and needs no key. It is a public web endpoint without a guarantee, so add a
provider of your own for daily use.

| Kind | Works with |
| --- | --- |
| Translation | Google, DeepL Free |
| AI in the cloud | Groq, OpenRouter, Gemini, Cerebras, Mistral, OpenAI, DeepSeek |
| AI on your machine | Ollama, LM Studio |
| Routers | 9Router, OmniRoute, FreeLLMAPI, LiteLLM, CLIProxyAPI, New API |
| Anything else | Any server that speaks the OpenAI API |

```bash
sdich providers                 # opens the window, with a link to each key page
sdich providers detect          # lists keys you already have, stores nothing
sdich providers import groq:x9Qa
sdich providers test groq
```

Each provider holds a pool of keys. A key that gets a rate limit rests for the time the server
asks, and the next key answers. When all keys of a provider rest, the next provider answers. A
provider that cannot be reached or has a server error rests for 60 seconds, and the popup names it.

<details>
<summary>Routers and how sdich picks a model</summary>

sdich expects a router at its usual local address, and **Set up** changes it. Paste the key that the
router created. OmniRoute and FreeLLMAPI pick the model themselves (`auto`). For the others sdich picks a
model with "free" in its name, never another one, because a router can sit in front of a paid account.

**Set up** also lists the models of a provider that has a key. "Automatic" shows the model that sdich
picks, and any other model in the list can be chosen instead, also a paid one.

</details>

## Privacy

- The selected text goes to the provider that answers, and to no one else.
- While an icon is on, sdich reads each new selection to decide whether to show one. The text stays
  in memory until you click. Text that an app marks as sensitive gets no icon.
- Keys are stored in the system keyring. Every screen and command shows only the last 4 characters.
- `~/.local/state/sdich/sdich.log` holds times, providers and lengths. It never holds text.
- `replace` never pastes into a terminal, never presses Enter, and pastes nothing when the window
  or the selection changed while it waited.

## Limits

- Hyprland. KDE Plasma 6 and Windows 11 to try out. macOS comes next, see the [roadmap](#roadmap).
- The icons open beside the pointer, so they can be far from text that was selected with the keyboard.
- Wayland does not tell whether a text can be edited. Replacing text on a web page changes nothing,
  and the popup keeps the translation for 3 seconds with a Copy button.
- With a fixed "Replace into" language, a sentence that is already in it can still go to the provider
  when sdich is not sure of the language. An unchanged answer is not pasted, a changed one is.
- The tray icon needs a bar with a tray, such as Waybar or Quickshell.
- Apps that do not offer the Wayland primary selection cannot be read. Use `sdich ocr` there.

## Roadmap

In this order, without dates:

1. **Windows, then macOS.** The same reading, replacing and icons, with an installer for each.
2. **A package in the AUR.** Then your system updates sdich.
3. **Your own words.** A list of names and terms that the AI keeps or always translates the same way.
4. **Answers as they are written.** Long AI translations appear word by word instead of all at once.
5. **A history you control.** Find an earlier translation again. Off at first, stored only on your
   machine, and cleared with one click.
6. **More Wayland desktops.** Niri and Sway first.

Missing something? [Open an issue](https://github.com/luukhoahoc/sdich/issues) and say what you
wanted to do.

## Development

```bash
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
tests/e2e/nested.sh             # all desktop tests, or: tests/e2e/nested.sh icon popup
tests/e2e/plasma.py             # the same for KDE Plasma, or: tests/e2e/plasma.py reading icons
tests/e2e/providers.py
```

`nested.sh` runs the tests in a Hyprland of their own, in a window on workspace 95, so the desktop
stays free. Do not open workspace 95 while they run, or the real pointer makes tests fail. Only the
tray icon of `tray` shows in the real bar. The tests need `yad`, `wtype`, `jq`, `kitty`, `socat`,
`grim` and `hypruse`. `plasma.py` uses a KWin that draws into memory, and its first lines list what it
needs. `providers.py` opens no window. A single script run without `nested.sh` drives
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
