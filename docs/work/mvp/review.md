# Review: mvp

Builder: Lia (Claude)
Reviewer: independent subagents (GPT-6 Luna), three in round 1 and one in round 2
Verdict: changes needed in round 2. The builder disputes both findings; the author decides

## Findings

Round 1, fixed:

1. The window was read after the selection, so a focus change could pair the text with another
   window.
2. The clipboard was not restored when a step failed.
3. Two screen captures used the same file.
4. The socket could fall back to the shared temporary directory, without a restrictive mode.
5. A slow reload delayed hotkeys.
6. `quit` followed by `start` trusted the old daemon (found by the builder while checking a report).
7. A key that passed a test stayed marked invalid (found by the builder).

Round 1, not defects: the popup without a selection is the message that asks for one, and the second
"sdich" window was the test editor.

Round 2, disputed:

1. "The clipboard keeps the translation when reading it fails." The early return leaves only
   `paste_through_clipboard`. `paste_over` runs the restore after it, and a failed read there counts
   as "still ours", so the old content comes back. This was read in the code, not provoked in a test.
2. "Another user can reach the socket in the fallback directory." Connecting needs write permission
   on the socket, and its mode is 600 (`lifecycle.sh` checks the mode).

Round 2, known and left as is:

- `sdich quit` reports success after 3 s even when the daemon still answers.
- When the focus moves while the selection is read, the popup says "no window has focus".
- A user who copies exactly the translated text during the paste gets the older clipboard back.
