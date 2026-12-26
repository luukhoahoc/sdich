# Proof: mvp

## Built

The riskiest slice runs on this machine: `sdich selection` reads the selected text, opens a GPUI
layer-shell popup at the pointer, translates, and fills the popup. The guarded paste, the second
risk in the plan, runs too.

| Step | Result |
|---|---|
| Popup at the pointer with the translation (AC-1) | passed |
| Popup never takes the keyboard focus (AC-2) | passed |
| Whole popup on screen, five pointer positions (AC-3, as read in the plan) | passed |
| Command to mapped popup, 20 runs (AC-4, limit 300 ms) | passed, median 27 ms, slowest 237 ms |
| Paste, refusal after a focus change, refusal in a terminal (AC-7, AC-8, AC-9) | passed |
| Vietnamese typed through fcitx Telex (AC-11) | passed, typed by the author |

## Evidence

- `evidence/e2e.txt`: output of every end-to-end test and the hashes of the tested binaries
- `evidence/telex.png`: Vietnamese typed in the input window
- `evidence/idle.txt`: memory and CPU while idle

## Learned

- GPUI works here, so the Slint fallback is not needed.
- The component library's window root draws a 20 px shadow margin inside the surface. The popup
  does without that root.
- The daemon uses 29 MB (PSS) before the first window and about 150 MB after it, because the GPU
  driver stays loaded. It uses no measurable CPU while idle.
