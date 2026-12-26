# Verification: Icon beside a selection, model picker, settings

The builder ran these checks on 2026-12-26. The hashes of the tested binaries are in
`evidence/e2e.txt`. The scripts ran in a nested Hyprland with a mock provider, so the real pointer
stayed free.

| ID | Result | Evidence |
|---|---|---|
| AC-1 | PASS | `evidence/e2e.txt` icon.sh: 262 ms after a drag, the slowest of 10 took 290 ms. Picture: `evidence/icon.png` |
| AC-2 | PASS | `evidence/e2e.txt` icon.sh |
| AC-3 | PASS | `evidence/e2e.txt` icon.sh |
| AC-4 | PASS | `evidence/e2e.txt` icon.sh |
| AC-5 | PASS | `evidence/e2e.txt` icon.sh |
| AC-6 | PASS | `evidence/e2e.txt` icon.sh, `evidence/checks.txt` is_translatable test |
| AC-7 | PASS | `evidence/e2e.txt` icon.sh |
| AC-8 | PASS | `evidence/e2e.txt` icon.sh |
| AC-9 | PASS | `evidence/e2e.txt` models.sh |
| AC-10 | PASS | `evidence/checks.txt` provider tests, `evidence/e2e.txt` models.sh |
| AC-11 | PASS | `evidence/e2e.txt` models.sh |
| AC-12 | PASS | `evidence/e2e.txt` settings.sh. Picture: `evidence/settings.png` |
| AC-13 | PASS | `evidence/checks.txt` a_config_of_the_first_version_loads_with_the_icon_on |
| AC-14 | PASS | `evidence/e2e.txt`, all scripts. The two MVP criteria that need the author by hand are still open there |
| AC-15 | PASS | `evidence/author.txt` |

## Not checked
- The tests select text in a GTK window only. Which other apps the author tried is not recorded.
- The icon on a second monitor or on a scaled one.
- The lists of real models were loaded once by hand for Groq and Gemini, not for the others.
