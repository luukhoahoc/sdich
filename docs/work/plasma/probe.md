# Can sdich run on KDE Plasma?

Tried on 2026-12-28 with KWin 6.8.3 in a virtual screen (`evidence/probe/run.sh sd.sh`), with the sdich of commit 3c35b28. A small script answered in place of Hyprland's socket. Nothing in sdich was changed.

| Part | On KWin | Result |
|---|---|---|
| Read the selection, and notice a new one | `ext_data_control_manager_v1`, through `wl-paste` as today | Works |
| Popup | `zwlr_layer_shell_v1`, as today | Works, 420 x 137, shown 51 ms after the command, the app keeps the focus |
| Translate with Google | Same code | Works |
| Paste over the selection | `org_kde_kwin_fake_input` instead of Hyprland's shortcut | Works, and the clipboard has its old content back |
| Pointer, monitor, active window | A KWin script, loaded over D-Bus | Works, about 6 ms for the call. Sending the answer back to sdich was not tried |
| Hotkeys | KGlobalAccel over D-Bus (`evidence/probe/hk.py`) | Meta+D was registered and reported when pressed. A key that is taken is told |
| Close on a click outside | KWin scripts report a window change, not every click | Not tried. The weakest point |
| Icons beside the selection, tray, region of the screen | | Not tried. `slurp` and `grim` need another protocol, so regions need Spectacle or the portal |

sdich 0.1.0 itself stops on Plasma with "Hyprland is not running".

KWin 6.8 hides `org_kde_kwin_fake_input` from sandboxed programs only. Plasma 6.6 also asked for a desktop file that names it.

Other desktops were not tried. Sway and Niri have the same popup and selection protocols, but each needs its own way to tell the pointer. GNOME has no layer shell, so the popup would need another design or an extension.

## Second try, the same day

Four of the open parts, on the same KWin (`evidence/probe/`). The files that ran are kept as they were, so the paths in them point to a scratch folder.

| Part | How | Result |
|---|---|---|
| Close on a click outside | A small KWin effect (`effect/main.js`, `ck.sh`) sees every mouse button | The surface closed at a click outside, 20 ms to load the effect. The daemon still took the popup for open, so it has to learn that. A click inside was not hit |
| KWin answers sdich | A KWin script calls back over D-Bus (`ask.js`, `back.sh`) | Pointer, window and screen arrive, 7 ms to load and run the script |
| Region of the screen | `spectacle -r -b -n -o FILE` | Drag, then Enter, writes the picture |
| Keys that KDE has | KGlobalAccel in a nested Plasma with its panel (`av.sh`) | Super+D is "Peek at Desktop". Super+Shift+D, Super+Alt+D, Super+Y, Super+Alt+T and Super+Alt+E are free |

Not tried yet: icons, tray, light and dark, a real session.
