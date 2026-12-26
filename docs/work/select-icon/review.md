# Review: Icon beside a selection, model picker, settings

Builder: Lia (Claude)
Reviewer: independent subagents (GPT-6 Luna), two in round 1 and one for the fixes
Verdict: PASS

## Findings

Round 1, fixed:

1. A change in the app overwrote what another program had written to `config.toml`.
2. Text typed in "Never show it in" was lost when the window closed at once.
3. The watcher never started again after a failed start, for example without `setpriv`.

Round 1, not defects: `auto` for OmniRoute and FreeLLMAPI is a decision that the README explains. A
model list is loaded again when the keys of its provider change, because a new key gets a new id.

Found by the builder in the tests: the first icon after a start took up to 612 ms. The daemon now
prepares the GPU at the start, so it uses about 100 MB from then on and not from the first popup.

The verdict is that of round 2, after the fixes. Round 2 read them and ran the unit tests. It found nothing. It did not run the desktop tests.
