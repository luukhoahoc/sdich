#!/usr/bin/env bash
# foxtran-parity AC-17: a hotkey picked in the settings works at once and changes only its own text
# in sdich.lua. Runs only inside nested.sh, because Hyprland must load the file of the test.
[ -n "${SDICH_NESTED:-}" ] || { echo "run: tests/e2e/nested.sh hotkeys" >&2; exit 1; }
source "$(dirname "$0")/lib.sh"
sdich quit >/dev/null
export SDICH_HYPR_DIR=$SDICH_NESTED/config
file=$SDICH_HYPR_DIR/sdich.lua
sdich setup hyprland --write >/dev/null
echo '-- a line of my own: "SUPER + D"' >>"$file"
hyprctl reload >/dev/null
# What the hotkeys run.
printf '#!/bin/sh\necho "$@" >>"%s/pressed"\n' "$work" >"$SDICH_NESTED/bin/sdich"
chmod +x "$SDICH_NESTED/bin/sdich"
keys() { sdich status --json | jq -r ".window.settings.hotkeys.$1"; }
keys_are() { [ "$(keys "$1")" = "$2" ]; }
is_idle() { keys_are busy false; }
pressed() { grep -qx "$1" "$work/pressed" 2>/dev/null; }
has_error() { [[ $(keys error) == *$1* ]]; }
pick() { # X Y TEXT
  click_window "$1" "$2"
  sleep 0.4
  type_text "$3"
  sleep 0.4
  wtype -s 100 -k Return -s 50
}

sdich settings
until_true 5 title_active sdich || fail "the window is not active"
sleep 1
click_window 60 192
until_true 2 keys_are keys.selection "SUPER + D" || fail "the page shows $(sdich status --json | jq -c .window.settings)"
shot hotkeys
cp "$file" "$work/before"

pick 760 80 j
until_true 5 keys_are keys.selection "SUPER + J" || fail "selection is $(keys keys.selection), $(keys error)"
until_true 5 is_idle
[ "$(keys error)" = null ] || fail "error: $(keys error)"
sed '0,/"SUPER + D"/s//"SUPER + J"/' "$work/before" | cmp - "$file" || fail "more than the key changed"
wtype -M logo -s 50 -k j -s 50 -m logo
until_true 2 pressed selection || fail "the new hotkey does nothing"
pass "AC-17 a new hotkey works at once, and only its text changed"

rm "$work/pressed"
wtype -M logo -s 50 -k d -s 50 -m logo
sleep 0.5
[ ! -e "$work/pressed" ] || fail "the old hotkey still works"
pass "AC-17 the old hotkey is free again"

cp "$file" "$work/before"
pick 760 80 y
until_true 5 has_error "Open the window" || fail "error: $(keys error)"
cmp "$work/before" "$file" || fail "a refused key was written"
pass "AC-17 a key of sdich itself is refused: $(keys error)"

shot refused
sed -i 's/"SUPER + ALT + E"/"SUPER + CTRL + J"/' "$file"
hyprctl reload >/dev/null
click_window 60 75
click_window 60 192
sdich settings
until_true 2 keys_are keys.smart "SUPER + CTRL + J" || fail "the edited file was not read"
cp "$file" "$work/before"
sleep 0.3
pick 760 260 e
until_true 5 has_error Emojis || fail "error: $(keys error)"
cmp "$work/before" "$file" || fail "a refused key was written"
pass "AC-17 a key of another action is refused: $(keys error)"
