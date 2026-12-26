#!/usr/bin/env bash
# AC-5, AC-10: the buttons work with a real pointer click. Needs hypruse.
source "$(dirname "$0")/lib.sh"
click() { hypruse pointer click --foreground "$1" "$2" >"$work/click" 2>&1 || fail "click: $(cat "$work/click")"; }
clipboard_is() { [ "$(wl-paste -n 2>/dev/null)" = "$1" ]; }
# popup_point X Y: a point in the popup; negative numbers count from the right or bottom edge
popup_point() {
  popup | jq -r --argjson x "$1" --argjson y "$2" \
    '.[0] | "\(if $x < 0 then .x + .w + $x else .x + $x end) \(if $y < 0 then .y + .h + $y else .y + $y end)"'
}
text="An idle window draws nothing."
editor sel "$text"
select_all "$text"
pointer 700 400
before=$(active)
sdich selection
until_true 3 phase_is done
sleep 0.4
click $(popup_point 34 -26)
until_true 2 clipboard_is "[dịch] $text" || fail "Copy gave '$(wl-paste -n)'"
[ "$(active)" = "$before" ] || fail "the click moved the focus"
pass "AC-5 the popup's Copy button works and the focus stays"
click $(popup_point -24 24)
until_true 2 popup_gone || fail "the close button did not close the popup"
pass "AC-5 the close button closes the popup"

pointer 700 400
sdich input
until_true 5 title_active sdich || fail "the window is not active"
sleep 0.3
wtype "Good tools stay out of the way."
sleep 1.2
click $(hyprctl activewindow -j | jq -r '"\(.at[0] + .size[0] - 70) \(.at[1] + .size[1] - 32)"')
until_true 2 clipboard_is "[dịch] Good tools stay out of the way." || fail "Copy gave '$(wl-paste -n)'"
pass "AC-10 the window's Copy button works"
