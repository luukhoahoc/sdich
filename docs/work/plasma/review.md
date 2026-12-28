# Review: plasma

Builder: Lia
Reviewer: two independent subagents (GPT-6 Luna), on e19313a
Verdict: CHANGES NEEDED on e19313a. The fix below waits for a second look.

The first reviewer ran only two of the ten scenarios, because of a wrong path. The builder ran the seven missing ones on the program: six passed, and the seventh is under "Known" in `verification.md`. The second reviewer read the code.

## Findings

| Finding | Result |
|---|---|
| Keys that the user still holds change the pasted Ctrl+V | Confirmed on the program and fixed, with a check in `plasma.py` that fails on the old build |
| Another program of the same user can answer for KWin and hide a terminal | Not reproduced in 150,000 forged answers. Such a program can press keys through KWin itself, so a check here would protect nothing |
| The KWin effect also closes the settings window | Wrong. Tried on the program: the settings stay open |
| The hotkeys stop when the session bus ends | Not changed. The session ends with its bus |
