# Spec: plasma

## Goal
sdich works on KDE Plasma 6 (Wayland) as it does on Hyprland: the same popup, icons, window and settings. The same program runs on both and picks the desktop at the start.

## Scope
- In: reading, replacing, popup, icons beside a selection, hotkeys and their settings page, tray, typing window, smart editing, text in a screen region, start with the session, light and dark.
- Out: Plasma on X11, Plasma 5, GNOME, Sway, Niri, packages for other distributions.

## Acceptance criteria
| ID | Criterion | Judge |
|---|---|---|
| AC-1 | On Plasma, the read hotkey opens the translation beside the pointer, and the app keeps the focus | `tests/e2e/plasma.sh` in a nested KWin |
| AC-2 | The replace hotkey pastes over the selection, and the clipboard has its old content back. Nothing is pasted when the window or the selection changed, or in a terminal (Konsole is one) | `tests/e2e/plasma.sh` |
| AC-3 | A click outside closes the popup and still reaches the window under it. A click inside and a pinned popup keep it open | `tests/e2e/plasma.sh` |
| AC-4 | The icons show beside a selection, and both do their work | `tests/e2e/plasma.sh` |
| AC-5 | The five hotkeys are registered with KDE and can be changed in the settings of sdich. A key that KDE or another app has is refused with the name of its owner, and never taken away | `tests/e2e/plasma.sh` |
| AC-6 | A region drawn with Spectacle is read and translated. Escape cancels without a popup | `tests/e2e/plasma.sh` |
| AC-7 | The tray icon and its menu show in the panel of Plasma | A picture of a nested Plasma |
| AC-8 | The setting "start with the session" adds and removes one file in `~/.config/autostart` | `tests/e2e/plasma.sh` |
| AC-9 | Without a choice in the settings, sdich follows light and dark of Plasma | A picture of each |
| AC-10 | On Hyprland nothing changes | `tests/e2e/nested.sh`, all checks |
| AC-11 | sdich does its daily work in a real Plasma session | The author, with a short list of steps |

## Risks and constraints
- Super+D belongs to KDE ("Peek at Desktop"). sdich uses Super+Shift+D to read there. Super+Alt+D, Super+Y, Super+Alt+T and Super+Alt+E were free in a new Plasma 6.8.3 profile and stay as on Hyprland.
- KWin tells every click only to its effects. sdich therefore writes one small effect to `~/.local/share/kwin/effects/sdich`, and loads it only while an unpinned popup is open.
- Pasting uses KWin's `org_kde_kwin_fake_input`. KWin 6.8 gives it to programs outside a sandbox; a later version may ask for more.
- A region needs Enter after the drag, because Spectacle works that way. sdich does not change the settings of Spectacle.
- New direct dependencies: `zbus`, `wayland-client`, `wayland-protocols-plasma`. All three are in `Cargo.lock` already.
- Tested on Plasma 6.8.3 only. GitHub's runners have no such KWin, so these checks run on the author's machine and not in CI.

## Plan
- [ ] `crates/platform`: `Desktop` becomes a choice between Hyprland and Plasma. New `plasma.rs`: pointer, monitor and active window through a KWin script that answers over D-Bus; paste; click watch
- [ ] Riskiest first: click outside. The effect closes the surface, and the daemon has to notice that (`crates/app/src/daemon.rs`)
- [ ] `crates/app/src/hotkeys/plasma.rs`: KGlobalAccel, with the keys kept by KDE; settings page
- [ ] `crates/platform/src/capture.rs`: Spectacle on Plasma
- [ ] Start with the session, light and dark, terminal list, texts that say "Hyprland" or "Omarchy"
- [ ] `tests/e2e/plasma.sh`, then the Hyprland checks again
- [ ] README, changelog, `sdich setup`
- [ ] The author tries it in a real session (AC-11)

## Open questions
