# Verification: foxtran parity

The builder ran these checks on 2026-12-27, after the last code change. `evidence/e2e.txt` has the hashes of the tested binaries.
The scripts ran in a nested Hyprland with a mock provider.

| ID | Result | Evidence |
|---|---|---|
| AC-1 | PASS | `evidence/e2e.txt` icon.sh. Picture: `evidence/icons.png` |
| AC-2 | PASS | `evidence/e2e.txt` icon.sh, replace.sh |
| AC-3 | PASS | `evidence/e2e.txt` icon.sh |
| AC-4 | PASS | `evidence/e2e.txt` smart.sh |
| AC-5 | PASS | `evidence/e2e.txt` smart.sh; the plain translation: `crates/core/tests/translation.rs`, `evidence/checks.txt` |
| AC-6 | PASS | `evidence/e2e.txt` smart.sh, settings.sh |
| AC-7 | PASS | `evidence/e2e.txt` smart.sh |
| AC-8 | PASS | `evidence/smart-samples.txt`. The author read them and kept all three styles on 2026-12-27 |
| AC-9 | PASS | `evidence/e2e.txt` popup.sh. Picture: `evidence/popup.png` |
| AC-10 | PASS | `evidence/e2e.txt` popup.sh |
| AC-11 | PASS | `evidence/e2e.txt` popup.sh |
| AC-12 | PASS | `evidence/checks.txt` a_silent_provider_rests_until_a_retry, resting_providers_are_asked_when_nobody_else_is_left |
| AC-13 | PASS | `evidence/checks.txt` google_has_a_second_address_for_a_refusal |
| AC-14 | PASS | `evidence/checks.txt` languages_have_unique_codes_and_a_code_for_each_service |
| AC-15 | PASS | `evidence/checks.txt` format_switches_remove_their_rule_from_every_instruction |
| AC-16 | PENDING | Tests pass: `evidence/checks.txt` labels, `evidence/e2e.txt` settings.sh. The author still has to view `evidence/settings.png` and `evidence/settings-vietnamese.png` |
| AC-17 | PASS | `evidence/e2e.txt` hotkeys.sh; unusual files: `evidence/checks.txt` hotkeys tests |
| AC-18 | PENDING | Tests pass: `evidence/e2e.txt` settings.sh, theme.sh. The author still has to view it on the desktop |
| AC-19 | PASS | `evidence/e2e.txt` tray.sh |
| AC-20 | PASS | `evidence/e2e.txt` lifecycle.sh |
| AC-21 | PASS | `evidence/checks.txt` a_config_of_the_first_version_loads_with_the_icon_on |
| AC-22 | PASS | `evidence/e2e.txt` icon.sh. An earlier full run on 2026-12-27 failed with 1 tick; every later run had 0 |
| AC-23 | PASS | `evidence/e2e.txt` secrets.sh |
| AC-24 | PASS | `evidence/e2e.txt`, `evidence/checks.txt` |

## Failed runs
Earlier full runs failed now and then in smart.sh, settings.sh and hotkeys.sh, each time at a key press
or a click. A visit to workspace 95 during the tests causes the same failure: 2 of 2 runs with visits
failed and 2 of 2 without passed, in a test desktop. That it caused each earlier failure is likely but not
recorded. `nested.sh` and the README now warn about it.

## Not checked
- By hand on the real desktop. The version was installed on 2026-12-27: the daemon, the tray icon, the
  five hotkeys, one translation by Google and one smart edit by Groq work there. The popup, the icons
  and the settings were not used on it yet.
- Replacing text in a browser, an Electron app or a Qt app. The tests use a GTK window.
- A scaled monitor.
- The real answer of Google's second address when the first one refuses. The test uses a local server.
