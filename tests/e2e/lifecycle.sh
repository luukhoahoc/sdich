#!/usr/bin/env bash
# What goes wrong around the happy path: nothing selected, impatient presses, dead daemons.
source "$(dirname "$0")/lib.sh"
put() { wl-copy "$@" >/dev/null 2>&1; }
windows() { hyprctl clients -j | jq '[.[] | select(.class == "sdich")] | length'; }
windows_are() { [ "$(windows)" = "$1" ]; }

put --primary --clear
sdich selection
until_true 2 phase_is failed || fail "no message without a selection"
[ "$(popup_field text)" = "Select some text first." ] || fail "message: $(popup_field text)"
sdich close
pass "without a selection the popup says so"

text="An idle window draws nothing."
editor sel "$text"
select_all "$text"
pointer 700 400
for _ in $(seq 9); do
  sdich selection
  [ "$(popup | jq length)" -le 1 ] || fail "two popups"
done
until_true 3 phase_is done || fail "no translation after quick presses"
sdich close
pass "nine quick presses leave one popup"

delay 1
wtype "Closed early."
select_all "Closed early."
sdich selection
sdich close
sleep 1.5
popup_gone || fail "the popup came back"
pass "a late answer does not reopen a closed popup"

wtype "Text before."
select_all "Text before."
sdich replace
wtype "Text after."
select_all "Text after."
until_true 4 phase_is done || fail "no translation"
until_true 2 test -n "$(popup_field note)" || sleep 0.5
[ "$(popup_field note)" = "Not pasted: the selection changed." ] || fail "note: $(popup_field note)"
primary_is "Text after." || fail "the field changed"
sdich close
delay 0
pass "a changed selection is not overwritten"

put --type image/png <"$root/fixtures/ocr/en-paragraph.png"
sdich replace
until_true 5 popup_is replaced true || fail "not pasted: $(popup_field note)"
wl-paste --type image/png 2>/dev/null | cmp - "$root/fixtures/ocr/en-paragraph.png" || fail "the image was lost"
pass "an image in the clipboard survives a replacement"

printf '%s\n' $(seq 1500) | put --primary
sdich selection
until_true 3 phase_is done
sleep 0.3
popup | jq -e --argjson m "$(hyprctl monitors -j | jq '.[] | select(.focused)')" \
  '.[0] | .y >= $m.y and .y + .h <= $m.y + $m.height / $m.scale' >/dev/null || fail "too high: $(popup)"
sdich close
pass "a long text stays on the screen"

sdich input
sdich input
until_true 3 windows_are 1 || fail "$(windows) windows"
dispatch "hl.dsp.window.close({ window = \"class:^sdich\$\" })"
until_true 3 windows_are 0 || fail "the window did not close"
sdich input
until_true 3 windows_are 1 || fail "the window did not open again"
pass "one window, and it opens again after closing"

for _ in 1 2 3; do
  sdich quit
  sdich start >/dev/null
  sleep 0.2
  sdich status >/dev/null || fail "no daemon after quit and start"
done
kill -9 "$(sdich status --json | jq .pid)"
sdich start >/dev/null & first=$!
sdich start >/dev/null & second=$!
wait "$first" "$second" || fail "start failed"
sleep 0.3
sdich status >/dev/null || fail "no daemon after a crash and two starts"
[ "$(stat -c %a "$SDICH_SOCKET")" = 600 ] || fail "socket mode $(stat -c %a "$SDICH_SOCKET")"
pass "the daemon survives restarts, a crash and a double start"

sdich quit
set_config autostart false
sdich start --session >/dev/null
if sdich status >/dev/null 2>&1; then fail "sdich started with the session"; fi
sdich smart off >/dev/null
sdich status >/dev/null || fail "a command did not start the daemon"
pass "parity AC-20 the switch stops the start with the session, and a command still starts sdich"

pkill -f "mock.py $port"
printf 'The provider is down.' | put --primary
sdich selection
until_true 5 phase_is failed || fail "no failure"
[[ $(popup_field text) == *Custom* ]] || fail "message: $(popup_field text)"
pass "a dead provider is named: $(popup_field text)"
