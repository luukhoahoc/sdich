# Spec: Icon beside a selection, model picker, settings

## Goal
Translate a selection with one click on a small icon next to it, choose the model of each provider from its real list, and change sdich's options in the app instead of in a file.

## Scope
- In: an icon after a selection made in any app; a model list in the form of each provider; a Settings tab.
- Out: editing hotkeys in the app (they stay in `~/.config/hypr/sdich.lua`), a model per language, an icon that follows a selection made with the keyboard, Windows and macOS.

**Icon.** After the selection has been still for 250 ms, a 28 px icon with the sdich mark opens beside the pointer. A click opens the usual popup in the same place. The icon goes away after 4 s, when the selection is cleared or changes, when another window gets the focus, or when a hotkey opens the popup. It is on by default and can be turned off.

**Privacy.** The selected text stays in memory. Nothing is sent to a provider and nothing is written to the log before the click. Text marked sensitive by its app shows no icon.

**No icon for:** fewer than 2 characters, text without a letter, a selection inside sdich, apps in the "Never show in" list.

**Model.** The form of a provider with a key shows a searchable list with the chat models that provider returns, and "Automatic" with the model it picks today in brackets. When the list cannot be loaded, the reason is shown and a name can be typed. Google and DeepL have no model.

**Settings.** Translate to, second language, show the icon, never show it in, OCR languages (the installed Tesseract packs), and the hotkeys as text. Every change is saved at once.

## Acceptance criteria
| ID | Criterion | Judge |
|---|---|---|
| AC-1 | After a mouse selection in a GTK window the icon opens within 500 ms of the last change, whole on the screen, and the window keeps the focus | `tests/e2e/icon.sh` |
| AC-2 | One selection that changes 20 times in a second opens one icon, not several | `tests/e2e/icon.sh` |
| AC-3 | A click on the icon opens the popup with the translation of that text | `tests/e2e/icon.sh` |
| AC-4 | The mock provider gets 0 requests and the log no line before the click | `tests/e2e/icon.sh` |
| AC-5 | The icon goes away in each of the cases listed above | `tests/e2e/icon.sh` |
| AC-6 | No icon for each of the cases under "No icon for", nor for sensitive text | unit test, `tests/e2e/icon.sh` |
| AC-7 | Turned off, no watcher process runs. Turned on and idle, the daemon and watcher use 0 CPU ticks in 8 s | `tests/e2e/icon.sh` |
| AC-8 | The watcher starts again after it is killed, and ends with the daemon | `tests/e2e/icon.sh` |
| AC-9 | The model list shows what the mock provider returns, filters while typing, and the chosen model is in the next request | `tests/e2e/models.sh` |
| AC-10 | "Automatic" sends the model picked by today's rule | unit test |
| AC-11 | A failed list shows the reason, and a typed model name is saved and used | `tests/e2e/models.sh` |
| AC-12 | Each setting changes `config.toml` and takes effect without a restart. Keys and unrelated settings in the file stay the same | `tests/e2e/settings.sh` |
| AC-13 | A `config.toml` written by the current version loads, with the icon on | unit test |
| AC-14 | The criteria of the MVP still pass | all scripts in `tests/e2e/` |
| AC-15 | The icon is useful and not in the way in the browser, the editor and the terminal | The author uses it |

## Risks and constraints
- **Annoyance is the main risk.** People also select text to copy or while reading. The delay, the 4 s limit, the app list and the switch are the answers; AC-15 decides.
- Apps report one selection as a burst. A 60 s trace of normal use on 2026-12-26 had 201 changes, often 3 to 10 ms apart and alternating between "empty" and "has text". So "empty" also waits for the 250 ms, and the text is read once after the burst, not at every change.
- A drag that pauses for 250 ms can show the icon early.
- A selection made with the keyboard shows the icon beside the pointer, which can be far from the text. The hotkey is the better way there.
- An app that never sets the primary selection shows no icon. The hotkey does not work there either.
- `config.toml` gets two new fields. An older sdich ignores them and drops them when it saves.
- Loading the model list sends the key to its own provider, as "Test" does today. No other host gets it.

## Plan
- [ ] Riskiest first: watcher, delay and icon surface (`platform/src/watch.rs`, `app/src/bubble.rs`), with AC-1 to AC-8. Fallback when the watcher is too noisy: the icon waits for a mouse release bind in `sdich.lua`
- [ ] Config fields and their checks (`core/src/config.rs`)
- [ ] Model list in the provider form (`app/src/providers.rs`, `core/src/translator.rs`)
- [ ] Settings tab (`app/src/settings.rs`, `app/src/window.rs`)
- [ ] One picture of the icon and the Settings tab for the author before the rest is polished
- [ ] README, all checks, independent review

## Open questions
None. The author decides on the defaults with this spec: icon on, 250 ms, 4 s, shown in terminals too.
