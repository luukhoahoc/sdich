# Review: foxtran parity

Builder: Lia (Claude Opus)
Reviewer: four GPT-6 Luna subagents in three rounds, each on a copy of the code
Verdict: CHANGES_REQUESTED in round 3, the last one. The builder fixed the finding, and no reviewer has seen that fix

The reviewers skipped many of the scenarios they were given. The builder ran most of those, so that
part is not independent.

## Findings

| Round | Found by | Finding | Result |
|---|---|---|---|
| 1 | reviewer | Two hotkeys for one command: a change touches only the first | Kept on purpose, with a test. The second one may be a choice of the user |
| 1 | builder | `icon_size` 0 or 100000 in the config was used as it is | Fixed: 20 to 64 px |
| 1 | builder | `sdich translate --smart` without an AI provider gave a wrong reason | Fixed |
| 1 | builder | In a small settings window words broke in the middle and nothing showed that the page scrolls | Fixed: rows wrap, scrollbar, each page opens at its top |
| 1 | builder | An error of "Start with the session" showed next to "Saved" | Fixed |
| 2 | reviewer | An error of `follow_session` when turning the switch off stays hidden | Rejected after reading the code: `setup_problem` takes every error and the General page shows it first. A write error itself was not provoked |
| 2 | builder | With "Replace into" English, short French or Vietnamese without accents counted as English and was not pasted | Fixed after round 2: only a sure detection stops the paste, or a translation that equals the text. Test: `only_text_already_in_the_language_to_replace_into_is_not_pasted` |
| 3 | reviewer | Any text that comes back unchanged was reported as "already in English", also French | Fixed: the note now says that the translation is the same as the text |
| 3 | builder | When the second translation, only for reading, failed, the first one was lost too | Fixed. Test: `an_unchanged_text_survives_a_failed_second_translation`, which failed before |

## Known limits
- Short text without accents can still get a wrong language label. Reading then goes to the main language.
- With a fixed "Replace into" language and smart editing off, a sentence already in that language can
  still go to the provider: the detector was unsure about English sentences of about 60 characters. If
  the answer differs from the text, it is pasted. The default, "Automatic", is not affected.
- A provider that accepts the connection and stays silent costs 30 s once, then it rests.
