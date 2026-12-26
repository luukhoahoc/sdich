#!/usr/bin/env bash
# AC-1, AC-2, AC-5: the popup shows the translation, never takes focus, and closes.
source "$(dirname "$0")/lib.sh"
text="An idle window draws nothing."
editor sel "$text"
select_all "$text"
pointer 700 400
before=$(active)
[ "$before" != none ] || fail "no window has focus"

delay 1
sdich selection
[ "$(active)" = "$before" ] || fail "focus moved when the popup opened"
until_true 1 popup_there || fail "no surface with namespace sdich-popup"
phase_is loading || fail "the popup does not show that it is loading"
until_true 3 phase_is done || fail "no translation: $(sdich status --json)"
[ "$(popup_field text)" = "[dịch] $text" ] || fail "wrong text: $(popup_field text)"
[ "$(active)" = "$before" ] || fail "focus moved while the popup was open"
pass "AC-1 the popup shows the translation"
pass "AC-2 the active window stayed $before"

sdich selection
until_true 1 popup_gone || fail "the second press did not close the popup"
pass "AC-5 the same hotkey closes the popup"

delay 0
sdich selection
until_true 3 phase_is done
# Typing replaces the selected text.
wtype "Something new."
select_all "Something new."
sdich selection
until_true 3 phase_is done
[ "$(popup | jq length)" = 1 ] || fail "more than one popup: $(popup)"
[ "$(popup_field source)" = "Something new." ] || fail "the popup kept the old text"
pass "AC-5 a new translation takes the place of the old popup"
