# Verification: plasma

Plasma 6.8.3 on Arch, 2026-12-28. `tests/e2e/plasma.py` (the spec calls it `plasma.sh`) uses the release build of `evidence/build.sha256` in a KWin that draws into memory, with real key presses and clicks. All 25 checks passed.

| ID | Result | Evidence |
|---|---|---|
| AC-1 | PASS | `evidence/plasma.log` |
| AC-2 | PASS | `evidence/plasma.log` |
| AC-3 | PASS | `evidence/plasma.log` |
| AC-4 | PASS | `evidence/plasma.log` |
| AC-5 | PASS | `evidence/plasma.log`, the page in `evidence/hotkeys.webp` |
| AC-6 | PASS | `evidence/plasma.log` |
| AC-7 | PASS | `evidence/panel-menu.webp`, `evidence/panel-window.webp` |
| AC-8 | PASS | `evidence/plasma.log` |
| AC-9 | PASS | `evidence/colours-light.webp`, `evidence/colours-dark.webp` |
| AC-10 | PASS | `evidence/hyprland.log`, 96 checks on the same build |
| AC-11 | FAIL | Not tried. On 2026-12-28 the author chose to release without it |

## Found by the checks and fixed
- sdich crashed when a hotkey came at the moment an icon opened. The code was new on this branch, and Hyprland had it too.
- A hotkey did nothing when KWin gave two scripts the same number. This can happen at any time beside other KWin scripts. sdich now notices it, and says so when a hotkey fails.
- Holding Super+Alt+D for 0.15 seconds or longer spoiled the paste, and sdich still said "Replaced". It now waits until the keys are up, for 5 seconds at most. Found by the review.

## Known
- Without a running KWin, `sdich start` waits 8 seconds and then only says that the daemon did not start. `sdich-daemon` names the reason.

## Not checked
- A real Plasma session: a second monitor, a scaled screen, a start with the session, Plasma's own notifications.
- Browsers and Electron apps on Plasma. The checks use a GTK text field and Konsole.
- Other versions of Plasma than 6.8.3. By the source of KWin, replacing needs 6.3 or newer.
