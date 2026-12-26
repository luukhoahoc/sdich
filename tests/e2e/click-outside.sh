#!/usr/bin/env bash
# A click outside closes the popup and still does its work in the window below. Needs hypruse.
source "$(dirname "$0")/lib.sh"
binds() { hyprctl binds -j | jq '[.[] | select(.key | test("^mouse:27[234]$")) | select(.non_consuming)] | length'; }
binds_are() { [ "$(binds)" = "$1" ]; }
press() { hypruse pointer click --foreground "$@" >"$work/click" 2>&1 || fail "click: $(cat "$work/click")"; }
box() { popup | jq -r --argjson x "$1" --argjson y "$2" '.[0] | "\(.x + $x) \(.y + $y)"'; }
open() {
  pointer 700 400
  sdich selection
  until_true 3 phase_is done || fail "no translation: $(sdich status --json)"
  until_true 1 binds_are $((own + 3)) || fail "$(binds) mouse binds with a popup, $own before"
}
text="An idle window draws nothing."
own=$(binds)
editor sel "$text"
select_all "$text"
read -r x y < <(hyprctl activewindow -j | jq -r '"\(.at[0]) \(.at[1])"')

open
press $(box 200 50)
sleep 0.4
popup_there || fail "a click inside closed the popup"
pass "a click inside keeps the popup"
press $((x + 60)) $((y + 200))
until_true 1 popup_gone || fail "a click outside left the popup open"
until_true 1 binds_are "$own" || fail "$(binds) mouse binds stayed, $own before"
pass "a click outside closes the popup and leaves no mouse bind"

# Nothing is selected in the window now. A drag on selected text would move that text.
printf '%s' "$text" | wl-copy --primary
open
hypruse pointer drag --foreground $((x + 14)) $((y + 22)) $((x + 120)) $((y + 22)) >"$work/drag" 2>&1 || fail "drag: $(cat "$work/drag")"
until_true 1 popup_gone || fail "a drag outside left the popup open"
part=$(wl-paste -p -n)
[ -n "$part" ] && [ "$part" != "$text" ] || fail "the drag did not select in the window below: '$part'"
pass "the same press selects '$part' in the window below"

select_all "$text"
open
press --button right $((x + 60)) $((y + 200))
until_true 1 popup_gone || fail "a right click outside left the popup open"
wtype -k Escape
pass "a right click outside closes it too"

# A held Super, and a bind of the user on the same button like the one that moves windows.
hyprctl eval 'sdich_test = hl.bind("SUPER + mouse:272", hl.dsp.event("sdich-test-user-bind"))' >/dev/null
socat -u "UNIX-CONNECT:$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock" - >"$work/events" &
printf '%s' "$text" | wl-copy --primary
open
wtype -M logo -s 1500 -m logo &
sleep 0.4
press $((x + 60)) $((y + 200))
until_true 1 popup_gone || fail "a click with Super held left the popup open"
wait $!
hyprctl eval 'sdich_test:remove() sdich_test = nil' >/dev/null
grep -aq sdich-test-user-bind "$work/events" || fail "the bind of the user did not run"
pass "it closes with Super held, and the Super bind of the user still runs"

delay 3
pointer 700 400
# A new text, because the answer for the old one is remembered.
printf 'A slow answer.' | wl-copy --primary
sdich selection
until_true 1 popup_there
phase_is loading || fail "the popup is not loading: $(sdich status --json)"
press $((x + 60)) $((y + 200))
until_true 1 popup_gone || fail "the popup stayed while loading"
sleep 3
popup_gone || fail "the late answer opened the popup again"
pass "it closes while loading, and the late answer does not bring it back"
delay 0

select_all "$text"
for _ in 1 2 3; do
  open
  sdich selection
  until_true 1 popup_gone
done
until_true 1 binds_are "$own" || fail "$(binds) mouse binds after quick use, $own before"
for _ in 1 2 3 4 5; do
  open
  sdich quit >/dev/null
  until_true 1 binds_are "$own" || fail "$(binds) mouse binds after quitting, $own before"
  sleep 0.3
  sdich start >/dev/null
done
pass "no mouse bind stays after quick use or after quitting with an open popup"
open
kill -9 "$(sdich status --json | jq .pid)"
until_true 2 popup_gone
sleep 3
binds_are $((own + 3)) || fail "$(binds) mouse binds after a crash, so this proves nothing"
press $((x + 60)) $((y + 200))
until_true 1 binds_are "$own" || fail "$(binds) mouse binds after a crash and a click, $own before"
sdich start >/dev/null
printf '%s' "$text" | wl-copy --primary
open
press $((x + 60)) $((y + 200))
until_true 1 popup_gone || fail "after a crash a click outside left the popup open"
pass "after a crash the binds remove themselves, and the next popup works"

hyprctl eval 'hl.monitor({ output = "SDICH-2", mode = "1280x720@60", position = "3000x100", scale = 1 })' >/dev/null
hyprctl output create headless SDICH-2 >/dev/null
trap 'hyprctl output remove SDICH-2 >/dev/null; cleanup' EXIT
second() { hyprctl monitors -j | jq -r '.[] | select(.name == "SDICH-2") | "\(.x) \(.y)"'; }
second_there() { [ "$(second)" = "3000 100" ]; }
until_true 2 second_there || fail "no second monitor: $(hyprctl monitors -j | jq -c '[.[] | [.name, .x, .y]]')"
sleep 0.5
read -r mx my < <(second)
dispatch "hl.dsp.cursor.move({ x = $((mx + 300)), y = $((my + 300)) })"
printf '%s' "$text" | wl-copy --primary
sdich selection
until_true 3 phase_is done
sleep 0.3
read -r px _ < <(box 0 0)
((px >= mx)) || fail "the popup is not on the second monitor: $(popup)"
press $(box 200 50)
sleep 0.4
popup_there || fail "on a second monitor a click inside closed the popup: $(popup)"
press $((mx + 20)) $((my + 20))
until_true 1 popup_gone || fail "on a second monitor a click outside left it open"
pass "it works the same on a second monitor at $mx,$my"
