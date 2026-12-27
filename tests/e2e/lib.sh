# Shared by the end-to-end tests. They open windows on workspace 95 and move the pointer, so do
# not use the desktop while they run. Build first: cargo build --release
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
bin=${SDICH_BIN:-$root/target/release}
work=$(mktemp -d)
port=$((20000 + RANDOM % 20000))
workspace=95
home_workspace=$(hyprctl activeworkspace -j | jq .id)
export SDICH_CONFIG_DIR=$work/config SDICH_STATE_DIR=$work/state SDICH_SOCKET=$work/sdich.sock
export SDICH_HYPR_DIR=$work/hypr
export SDICH_THEME_DIR=${SDICH_THEME_DIR:-$work/theme}
mkdir -p "$SDICH_CONFIG_DIR" "$SDICH_THEME_DIR" "$work/bin"
# Keeps the messages of the tests off the desktop and in a file.
printf '#!/bin/sh\nfor last; do :; done\necho "$last" >>"%s/notes"\n' "$work" >"$work/bin/notify-send"
chmod +x "$work/bin/notify-send"
export PATH=$work/bin:$PATH
cat >"$SDICH_CONFIG_DIR/config.toml" <<TOML
language = "en"
chain = ["custom"]
[providers.custom]
base_url = "http://127.0.0.1:$port"
model = "mock"
TOML

sdich() { "$bin/sdich" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "ok: $*"; }
delay() { echo "$1" >"$work/delay"; }
dispatch() {
  local answer
  answer=$(hyprctl dispatch "$1") || { echo "dispatch $1: $answer" >&2; return 1; }
}
active() { hyprctl activewindow -j | jq -r '.address // "none"'; }
# Moves the pointer to a position inside the focused monitor.
pointer() {
  local origin
  origin=$(hyprctl monitors -j | jq -r --argjson x "$1" --argjson y "$2" \
    '.[] | select(.focused) | "x = \(.x + $x), y = \(.y + $y)"')
  dispatch "hl.dsp.cursor.move({ $origin })"
}
popup() { hyprctl layers -j | jq -c '[.. | objects | select(.namespace? == "sdich-popup")]'; }
popup_field() { sdich status --json | jq -r ".popup.$1 | if . == null then \"\" else . end"; }

# until_true SECONDS COMMAND...
until_true() {
  local end=$(($(date +%s%N) + $1 * 1000000000))
  shift
  until "$@"; do
    (($(date +%s%N) < end)) || return 1
    sleep 0.02
  done
}
# Clicks at a position inside the popup. A negative one counts from the right or the bottom.
click_popup() {
  click $(popup | jq -r --argjson x "$1" --argjson y "$2" '.[0] |
    "\(.x + $x + (if $x < 0 then .w else 0 end)) \(.y + $y + (if $y < 0 then .h else 0 end))"')
}
popup_is() { [ "$(popup_field "$1")" = "$2" ]; }
icon() { hyprctl layers -j | jq -c '[.. | objects | select(.namespace? == "sdich-icon")]'; }
icon_gone() { [ "$(icon)" = "[]" ]; }
icon_there() { [ "$(icon)" != "[]" ]; }
click() { hypruse pointer click --foreground "$1" "$2" >"$work/click" 2>&1 || fail "click: $(cat "$work/click")"; }
# Clicks at a position inside the main window.
click_window() {
  click $(hyprctl clients -j | jq -r --argjson x "$1" --argjson y "$2" \
    '.[] | select(.class == "sdich") | "\(.at[0] + $x) \(.at[1] + $y)"')
}
shot() { [ -z "${SHOT:-}" ] || { sleep 0.4; grim "$SHOT-$1.png"; }; }
# Translates TEXT through the popup and prints FIELD of the request the provider got.
request_for() {
  printf '%s' "$1" | wl-copy --primary
  sleep 0.2
  sdich selection
  until_true 3 phase_is done || fail "no translation of '$1': $(sdich status --json)"
  sdich close
  until_true 1 popup_gone
  requests | jq -r --arg text "$1" "select(.text == \$text) | .$2"
}
requests() { cat "$work/requests" 2>/dev/null || true; }
phase_is() { [ "$(popup_field phase)" = "$1" ]; }
popup_gone() { [ "$(popup)" = "[]" ]; }
popup_there() { [ "$(popup)" != "[]" ]; }
title_active() { [ "$(hyprctl activewindow -j | jq -r '.title // ""')" = "$1" ]; }

# Opens yad with an editable text and prints the edited text to $work/NAME.out when it closes.
editor() {
  local name=$1 text=$2
  printf '%s' "$text" >"$work/$name.txt"
  yad --title="sdich test $name" --text-info --editable --wrap \
    --width=700 --height=300 --filename="$work/$name.txt" --button=OK:0 \
    >"$work/$name.out" 2>/dev/null &
  until_true 5 title_active "sdich test $name" || fail "the $name window did not open"
  sleep 0.3
}
# wtype leaves a keymap with only the keys it typed, and Hyprland then cannot find "A" or "V".
# Releasing keys that are not pressed loads a keymap with the ones the tests need.
load_keys() {
  wtype -p a -p v -p Return
  sleep 0.1
}
# On a desktop without a real keyboard, a new window gets no key from wtype before this Shift.
type_text() {
  dispatch 'hl.dsp.send_shortcut({ mods = "", key = "Shift_L" })'
  sleep 0.2
  wtype -d 10 "$1"
}
select_all() {
  load_keys
  dispatch 'hl.dsp.send_shortcut({ mods = "CTRL", key = "A" })'
  until_true 3 primary_is "$1" || fail "the selection is '$(wl-paste -p -n 2>/dev/null)'"
}
# set_config NAME VALUE: changes a top-level setting by hand.
set_config() {
  local file=$SDICH_CONFIG_DIR/config.toml
  { echo "$1 = $2"; grep -v "^$1 = " "$file"; } >"$work/new-config"
  cp "$work/new-config" "$file"
}
# Makes the daemon read a config that was edited by hand.
reload() {
  echo '{"command": "reload"}' | socat -t 5 - "UNIX-CONNECT:$SDICH_SOCKET" >"$work/reload"
  jq -e .ok "$work/reload" >/dev/null || fail "reload: $(cat "$work/reload")"
}
primary_is() { [ "$(wl-paste -p -n 2>/dev/null)" = "$1" ]; }

cleanup() {
  local code=$?
  sdich quit >/dev/null 2>&1 || true
  jobs -p | xargs -r kill 2>/dev/null || true
  dispatch "hl.dsp.focus({ workspace = $home_workspace })" || true
  rm -rf "$work"
  exit "$code"
}
trap cleanup EXIT
trap 'echo "FAIL: line $LINENO: $BASH_COMMAND" >&2' ERR

delay 0
python3 "$root/tests/e2e/mock.py" "$port" "$work" &
until_true 10 eval '(: <"/dev/tcp/127.0.0.1/$port") 2>/dev/null' || { echo "the mock did not start" >&2; exit 1; }
dispatch "hl.dsp.focus({ workspace = $workspace })"
sdich start >/dev/null
