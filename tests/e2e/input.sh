#!/usr/bin/env bash
# AC-10: typed text is translated after a pause.
source "$(dirname "$0")/lib.sh"
window_field() { sdich status --json | jq -r ".window.$1 // \"\""; }
window_done() { [ "$(window_field phase)" = done ]; }
sdich input
until_true 5 title_active sdich || fail "the window is not active"
sleep 0.3
type_text "Good tools stay out of the way."
until_true 5 window_done || fail "no translation: $(sdich status --json)"
[ "$(window_field text)" = "[dịch] Good tools stay out of the way." ] || fail "wrong: $(window_field text)"
pass "AC-10 typed text was translated"
[ -z "${SHOT:-}" ] || { sleep 0.3; grim "$SHOT-translate.png"; sdich providers; sleep 1.5; grim "$SHOT-providers.png"; }
