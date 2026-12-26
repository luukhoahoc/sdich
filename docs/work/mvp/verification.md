# Verification: mvp

The builder ran these checks on 2026-12-26. The hashes of the tested binaries are in
`evidence/e2e.txt`.

| ID | Result | Evidence |
|---|---|---|
| AC-1 | PASS | `evidence/e2e.txt` selection.sh |
| AC-2 | PASS | `evidence/e2e.txt` selection.sh |
| AC-3 | PASS | `evidence/e2e.txt` placement.sh, with the reading of the edge case given in the plan |
| AC-4 | PASS | `evidence/e2e.txt` latency.sh: median 27 ms, slowest 237 ms |
| AC-5 | PASS | `evidence/e2e.txt` selection.sh, buttons.sh (synthetic pointer clicks) |
| AC-6 | PASS | `evidence/checks.txt` direction tests |
| AC-7 | PASS | `evidence/e2e.txt` replace.sh, lifecycle.sh |
| AC-8 | PASS | `evidence/e2e.txt` replace.sh |
| AC-9 | PASS | `evidence/e2e.txt` replace.sh, with kitty only |
| AC-10 | PASS | `evidence/e2e.txt` input.sh, buttons.sh |
| AC-11 | NOT RUN | A person has to type it: `wtype` bypasses fcitx, also in a GTK window |
| AC-12 | PASS | `evidence/checks.txt` ocr_reads_the_english_fixture |
| AC-13 | PARTLY | `evidence/e2e.txt` region.sh: a stub answers for the drag, the rest is real |
| AC-14 | PASS | `evidence/checks.txt` ocr_missing_pack |
| AC-15 | PASS | `evidence/checks.txt` detect test |
| AC-16 | PARTLY | `evidence/checks.txt` presets test, without GitHub Models (see the plan). Nobody clicked a link yet |
| AC-17 | PASS | `evidence/checks.txt` key_test |
| AC-18 | PASS | `evidence/checks.txt` pool tests, `evidence/e2e.txt` providers.py |
| AC-19 | PASS | `evidence/checks.txt` chain test |
| AC-20 | PASS | `evidence/e2e.txt` secrets.sh, providers.py |
| AC-21 | PASS | `evidence/checks.txt` keyring_absent. The notice on the screen was not viewed |
| AC-22 | PASS | `evidence/e2e.txt` secrets.sh |
| AC-23 | PASS | `evidence/e2e.txt` theme.sh with a fixture theme. The real theme was not switched |
| AC-24 | PASS | `evidence/checks.txt` theme_fallback |
| AC-25 | PASS | `evidence/checks.txt` setup test |
| AC-26 | PASS | `evidence/checks.txt` keyless test, `evidence/keyless-real.txt` |
| AC-27 | PASS | `evidence/checks.txt` |
| AC-28 | PASS | `docs/brand/README.md`; the author accepted the mark on 2026-12-26: "Ok chốt logo này" |

## Not checked

- AC-11, and the parts of AC-13 and AC-16 that need a person.
- `sdich-daemon` was built again after the logo change. Unit tests, fmt and clippy passed on that
  source; the end-to-end tests were not run again, so its hash differs from `evidence/e2e.txt`.
- No request was sent with a real key of the author. Only keyless Google was used for real.
- More than one monitor, and a monitor scale other than 1.
- `evidence/idle.txt` and `evidence/keyless-real.txt` were measured before the fixes of review
  round 1.
