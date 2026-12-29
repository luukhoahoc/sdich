#!/usr/bin/env bash
# The icons beside a selection: select-icon AC-1 to AC-8, foxtran-parity AC-1 to AC-3 and AC-22.
# Needs hypruse and socat.
source "$(dirname "$0")/lib.sh"
text="An idle window draws nothing."
daemon=$(sdich status --json | jq .pid)
watcher() { pgrep -P "$daemon" -x wl-paste || true; }
watcher_runs() { [ -n "$(watcher)" ]; }
watcher_stopped() { [ -z "$(watcher)" ]; }
ticks() { # CPU ticks of the daemon and its children
  local pid sum=0
  for pid in "$daemon" $(pgrep -P "$daemon"); do
    sum=$((sum + $(awk '{ print $14 + $15 }' "/proc/$pid/stat")))
  done
  echo "$sum"
}
click_icon() { # read or replace, when both show
  local x=14
  [ "$1" = read ] || x=46
  click $(icon | jq -r --argjson x "$x" '.[0] | "\(.x + $x) \(.y + 14)"')
}
tip() { hyprctl layers -j | jq -c '[.. | objects | select(.namespace? == "sdich-tip")]'; }
tip_there() { [ "$(tip)" != "[]" ]; }
tip_gone() { [ "$(tip)" = "[]" ]; }
icon_width() { [ "$(icon | jq '.[0].w')" = "$1" ]; }
setting() { # changes a line of the config, or adds it
  sed -i "/^$1 = /d" "$SDICH_CONFIG_DIR/config.toml"
  sed -i "1i $1 = $2" "$SDICH_CONFIG_DIR/config.toml"
  reload
}
choose() { printf '%s' "$1" | wl-copy --primary "${@:2}"; }
no_icon() { ! until_true 1 icon_there || fail "an icon for $1"; }
icon_for() {
  choose "$1"
  until_true 2 icon_there || fail "no icon for '$1'"
}
milliseconds() { echo $((($(date +%s%N) - $1) / 1000000)); }

until_true 3 watcher_runs || fail "no watcher"
sleep 1.5
before=$(ticks)
sleep 8
used=$(($(ticks) - before))
[ "$used" = 0 ] || fail "$used CPU ticks in 8 idle seconds"
pass "AC-7 the idle daemon and watcher used 0 CPU ticks in 8 s"

editor sel "$text"
window=$(active)
read -r x y < <(hyprctl activewindow -j | jq -r '"\(.at[0]) \(.at[1])"')
hypruse pointer drag --foreground $((x + 14)) $((y + 22)) $((x + 420)) $((y + 30)) >"$work/drag" 2>&1 ||
  fail "drag: $(cat "$work/drag")"
start=$(date +%s%N)
until_true 2 icon_there || fail "no icon after a mouse selection of '$(wl-paste -p -n)'"
took=$(milliseconds "$start")
chosen=$(wl-paste -p -n)
[ -n "$chosen" ] || fail "nothing was selected"
[ "$took" -le 500 ] || fail "the icon took $took ms"
[ "$(active)" = "$window" ] || fail "the icon took the focus"
pass "AC-1 the icon opened $took ms after a mouse selection and the focus stayed"
[ -z "$(requests)" ] || fail "a request before the click: $(requests)"
[ ! -s "$SDICH_STATE_DIR/sdich.log" ] || fail "a log line before the click"
pass "AC-4 no request and no log line before the click"
[ "$(icon | jq '.[0].w')" = 60 ] || fail "not two icons: $(icon)"
pass "parity AC-1 both icons show side by side"
[ -z "${SHOT:-}" ] || grim "$SHOT-icon.png"
click_icon read
until_true 3 phase_is done || fail "no translation after the click: $(sdich status --json)"
[ "$(popup_field source)" = "$chosen" ] || fail "translated '$(popup_field source)', not '$chosen'"
until_true 1 icon_gone || fail "the icon stayed beside the popup"
[ "$(active)" = "$window" ] || fail "the click moved the focus"
pass "AC-3 a click on the icon opened the popup with the translation of '$chosen'"
sdich close
until_true 1 popup_gone

read -r width height < <(hyprctl monitors -j | jq -r '.[] | select(.focused) | "\(.width) \(.height)"')
for at in "$((width - 2)) 300" "300 $((height - 2))" "$((width - 2)) $((height - 2))"; do
  pointer $at
  icon_for "Edge $at"
  icon | jq -e --argjson w "$width" --argjson h "$height" \
    '.[0] | .x >= 0 and .y >= 0 and .x + .w <= $w and .y + .h <= $h' >/dev/null || fail "at $at: $(icon)"
done
pass "AC-1 the icon is whole on the screen at the edges"
pointer 500 400

choose ""
until_true 1 icon_gone
slowest=0
for step in $(seq 10); do
  choose "Timed selection $step"
  start=$(date +%s%N)
  until_true 2 icon_there || fail "no icon in round $step"
  took=$(milliseconds "$start")
  slowest=$((took > slowest ? took : slowest))
  wl-copy --primary --clear
  until_true 1 icon_gone
done
[ "$slowest" -le 500 ] || fail "the slowest of 10 icons took $slowest ms"
pass "AC-1 the slowest of 10 icons took $slowest ms"
socat -u "UNIX-CONNECT:$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock" - >"$work/events" &
sleep 0.2
for step in $(seq 20); do
  choose "Selection number $step"
  sleep 0.04
done
sleep 1
opened=$(grep -c 'openlayer>>sdich-icon' "$work/events" || true)
[ "$opened" = 1 ] || fail "20 changes opened $opened icons"
pass "AC-2 20 quick changes opened one icon"

icon_for "It leaves alone."
start=$(date +%s%N)
until_true 6 icon_gone || fail "the icon stayed for 6 s"
took=$(milliseconds "$start")
((took > 3000 && took < 5000)) || fail "the icon left after $took ms"
pass "AC-5 the icon left after $took ms"
icon_for "The selection is cleared."
wl-copy --primary --clear
until_true 1 icon_gone || fail "the icon stayed after the selection was cleared"
pass "AC-5 the icon left when the selection was cleared"
# Selected by another program, so a click in the editor leaves the selection as it is.
read -r x y < <(hyprctl activewindow -j | jq -r '"\(.at[0]) \(.at[1])"')
binds() { hyprctl binds -j | jq '[.[] | select(.key | test("^mouse:27[234]$")) | select(.non_consuming)] | length'; }
binds_are() { [ "$(binds)" = "$1" ]; }
own=$(binds)
icon_for "The click keeps this."
until_true 1 binds_are $((own + 3)) || fail "$(binds) mouse binds with an icon, $own before"
click $((x + 60)) $((y + 200))
until_true 1 icon_gone || fail "the icon stayed after a click outside"
[ "$(wl-paste -p -n)" = "The click keeps this." ] || fail "the click changed the selection, so this proves nothing"
until_true 1 binds_are "$own" || fail "$(binds) mouse binds stayed, $own before"
pass "AC-5 the icon left after a click outside, although the selection stayed"
pointer 500 400
icon_for "The first text."
choose "The second text."
until_true 1 icon_gone || fail "the icon stayed for a new selection"
until_true 2 icon_there || fail "no icon for the new selection"
pass "AC-5 a new selection takes the old icon away and gets its own"
sdich selection
until_true 1 icon_gone || fail "the icon stayed with the popup"
until_true 2 phase_is done
[ "$(popup_field source)" = "The second text." ] || fail "wrong text in the popup"
sdich close
pass "AC-5 the hotkey takes the icon away"
icon_for "The focus moves."
editor other "Another window"
until_true 1 icon_gone || fail "the icon stayed after the focus moved"
pass "AC-5 the icon left when another window got the focus"

sleep 0.5
choose "x" && no_icon "one letter"
choose "1,250.00" && no_icon "a number"
choose "a password" --sensitive && no_icon "sensitive text"
pass "AC-6 no icon for one letter, a number and sensitive text"
class=$(hyprctl activewindow -j | jq -r .class)
sed -i "1i icon_never_in = [\"${class^^}\"]" "$SDICH_CONFIG_DIR/config.toml"
reload
choose "Text in a hidden app" && no_icon "an app in the list"
sed -i 1d "$SDICH_CONFIG_DIR/config.toml"
reload
icon_for "Text in the same app"
pass "AC-6 no icon in the app '$class' while it is in the list"
sdich input
until_true 5 title_active sdich || fail "the window is not active"
choose "Text in the window of sdich" && no_icon "sdich itself"
pass "AC-6 no icon in the window of sdich"

old=$(watcher)
kill -9 "$old"
until_true 5 watcher_runs || fail "the watcher did not start again"
[ "$(watcher)" != "$old" ] || fail "the watcher was not killed"
pass "AC-8 a killed watcher starts again"
sdich quit
until_true 3 test ! -e "/proc/$daemon"
sdich start >/dev/null
daemon=$(sdich status --json | jq .pid)
until_true 3 watcher_runs || fail "no watcher after a restart"
sleep 1.5

field="xin chào mọi người"
editor paste "$field"
window=$(active)
select_all "$field"
until_true 2 icon_there || fail "no icon for the text field"
read -r x y < <(icon | jq -r '.[0] | "\(.x + 46) \(.y + 14)"')
dispatch "hl.dsp.cursor.move({ x = $x, y = $y })"
until_true 2 tip_there || fail "no name for the icon under the pointer"
[ "$(active)" = "$window" ] || fail "the name took the focus"
shot tip
sleep 4
icon_there || fail "the icon left under the pointer"
printf 'keep me' | wl-copy >/dev/null 2>&1
delay 1.5
click "$x" "$y"
until_true 1 tip_gone || fail "the name stayed after the click"
sleep 0.5
icon_there || fail "the icon left before the text was replaced"
shot busy
until_true 5 popup_is replaced true || fail "not replaced: $(sdich status --json)"
until_true 1 icon_gone || fail "the icon stayed after the replacement"
shot replaced
[ "$(wl-paste -n)" = "keep me" ] || fail "the clipboard became '$(wl-paste -n)'"
[ "$(active)" = "$window" ] || fail "the replacement moved the focus"
dispatch "hl.dsp.cursor.move({ x = 20, y = 20 })"
start=$(date +%s%N)
until_true 5 popup_gone || fail "the popup stayed after the replacement"
load_keys
dispatch 'hl.dsp.send_shortcut({ mods = "CTRL", key = "Return" })'
until_true 3 test -s "$work/paste.out" || fail "yad gave no text"
[ "$(cat "$work/paste.out")" = "[dịch] $field" ] || fail "the field holds '$(cat "$work/paste.out")'"
pass "parity AC-2 the replace icon replaced exactly the selection and the clipboard stayed"
delay 0

dispatch "hl.dsp.focus({ window = \"title:^sdich test other\$\" })"
until_true 2 title_active "sdich test other"
setting replace_icon false
icon_for "Only the first icon"
until_true 1 icon_width 28 || fail "the replace icon is on: $(icon)"
setting icon false
until_true 2 watcher_stopped || fail "a watcher runs while both icons are off"
sdich selection
until_true 3 phase_is done || fail "the hotkey needs the icon"
sdich close
pass "parity AC-1 no watcher runs while both icons are off, and the hotkey works"
setting replace_icon true
until_true 2 watcher_runs || fail "no watcher for the replace icon"
sleep 1.5
icon_for "Only the second icon"
until_true 1 icon_width 28 || fail "the read icon is on: $(icon)"
setting icon true
wl-copy --primary --clear
until_true 1 icon_gone
setting icon_size 40
icon_for "Two large icons"
until_true 1 icon_width 84 || fail "wrong size: $(icon)"
setting icon_size 28
pass "parity AC-1 each switch hides its own icon, and the size follows the setting"
kitty --title "sdich test term" sh -c "cat >$work/term.out" >/dev/null 2>&1 &
until_true 8 title_active "sdich test term" || fail "kitty did not open"
sleep 0.5
icon_for "Text in a terminal"
until_true 1 icon_width 28 || fail "two icons in a terminal: $(icon)"
click $(icon | jq -r '.[0] | "\(.x + 14) \(.y + 14)"')
until_true 3 phase_is done || fail "the icon in a terminal is not the read icon"
[ "$(popup_field replaced)" != true ] || fail "pasted into a terminal"
[ ! -s "$work/term.out" ] || fail "text reached the terminal"
sdich close
pass "parity AC-3 a terminal gets only the read icon"
until_true 2 watcher_runs || fail "no watcher after the icon was turned on"
last=$(watcher)
kill -9 "$daemon"
until_true 2 test ! -e "/proc/$last" || fail "the watcher outlived the daemon"
pass "AC-8 the watcher ends with a killed daemon"

# A daemon that cannot find setpriv at first.
mkdir "$work/path"
for program in $(compgen -c | sort -u); do
  file=$(type -P "$program" || true)
  [ -z "$file" ] || [ "$program" = setpriv ] || ln -sf "$file" "$work/path/$program"
done
setpriv=$(type -P setpriv)
PATH=$work/path sdich start
daemon=$(sdich status --json | jq .pid)
sleep 1
watcher_stopped || fail "a watcher without setpriv"
ln -s "$setpriv" "$work/path/setpriv"
until_true 12 watcher_runs || fail "the watcher did not start after setpriv was installed"
pass "AC-8 the watcher starts once setpriv is installed"
