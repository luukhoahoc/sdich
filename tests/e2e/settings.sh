#!/usr/bin/env bash
# select-icon AC-12, foxtran-parity AC-6: each setting is saved at once and works without a restart.
# Needs hypruse.
source "$(dirname "$0")/lib.sh"
config=$SDICH_CONFIG_DIR/config.toml
value() { python3 -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb")).get(sys.argv[2]))' "$config" "$1"; }
value_is() { [ "$(value "$1")" = "$2" ]; }
rest() { # what no control in this test may change
  python3 - "$config" <<'PY'
import json, sys, tomllib
config = tomllib.load(open(sys.argv[1], "rb"))
kept = ("chain", "providers", "terminals", "language")
print(json.dumps({name: config.get(name) for name in kept}, sort_keys=True))
PY
}
pick() { # ROW TEXT: chooses a language in the drop-down of a row
  click_window 675 "$1"
  sleep 0.4
  type_text "$2"
  sleep 0.4
  wtype -s 100 -k Return -s 50
}
page() { # NAME: opens a page of the settings
  local y=75 name
  for name in general translation smart hotkeys appearance about; do
    [ "$name" = "$1" ] && break
    y=$((y + 39))
  done
  click_window 60 "$y"
  until_true 1 page_is "$1" || fail "the page $1 did not open"
}
page_is() { [ "$(sdich status --json | jq -r .window.settings.page)" = "$1" ]; }
smart() { python3 -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb")).get("smart", {}).get(sys.argv[2]))' "$config" "$1"; }
smart_is() { [ "$(smart "$1")" = "$2" ]; }
has_watcher() { pgrep -P "$daemon" -x wl-paste >/dev/null; }
has_no_watcher() { ! has_watcher; }

# Two language packs, whatever this machine has.
printf '#!/bin/sh\necho "List of available languages (3):"\nprintf "eng\\nosd\\nvie\\n"\n' >"$work/bin/tesseract"
chmod +x "$work/bin/tesseract"
sdich quit >/dev/null
cat >>"$config" <<'TOML'
[providers.groq]
model = "some-model"
[[providers.groq.keys]]
id = "k1"
tail = "x9Qa"
TOML
sed -i '1i terminals = ["kitty", "my-terminal"]\nsecond = "en"\ntarget = "vi"\nocr_lang = "eng"\nicon = true\nicon_never_in = []' "$config"
before=$(rest)
sdich settings
daemon=$(sdich status --json | jq .pid)
until_true 5 title_active sdich || fail "the window is not active"
sleep 1

page translation
pick 79 japan
until_true 2 value_is target ja || fail "target is $(value target)"
request_for "Into another language" prompt | grep -q Japanese || fail "the request does not ask for Japanese: $(requests)"
pass "AC-12 the target language is saved and used"
pick 133 japan
until_true 2 value_is second ja || fail "second is $(value second)"
value_is target en || fail "both languages are $(value target)"
pass "AC-12 the same second language swaps the two"

pick 196 engl
until_true 2 value_is replace_into en || fail "replace_into is $(value replace_into)"
pass "parity: the language for replacing is saved"

page smart
click_window 785 88
until_true 2 smart_is on True || fail "smart editing is $(smart on)"
click_window 400 330
dispatch 'hl.dsp.send_shortcut({ mods = "CTRL", key = "End" })'
type_text " Use short words."
until_true 3 grep -q "Use short words" "$config" || fail "the prompt is $(smart prompts)"
shot smart
click_window 770 234
until_true 2 smart_is prompts "{}" || fail "the prompt is $(smart prompts)"
shot reset
pass "parity AC-6 an edited prompt is saved while typing, and Reset brings the default back"

page general
has_watcher || fail "no watcher at the start"
click_window 675 214
type_text "yad, Some-App"
until_true 3 value_is icon_never_in "['yad', 'Some-App']" || fail "the list is $(value icon_never_in)"
pass "AC-12 the list of apps is saved while typing"
click_window 773 276
until_true 2 value_is ocr_lang eng+vie || fail "ocr_lang is $(value ocr_lang)"
pass "AC-12 a second OCR language is saved"
shot settings
click_window 785 88
until_true 2 value_is icon False || fail "icon is $(value icon)"
click_window 785 151
until_true 2 value_is replace_icon False || fail "replace_icon is $(value replace_icon)"
until_true 2 has_no_watcher || fail "the watcher still runs"
sleep 0.3 # the switch must be drawn as off before the next click
click_window 785 151
until_true 2 value_is replace_icon True || fail "replace_icon is $(value replace_icon)"
click_window 785 88
until_true 2 value_is icon True || fail "icon is $(value icon)"
until_true 2 has_watcher || fail "the watcher did not come back"
pass "AC-12 the icon switch starts and stops the watcher"

click_window 785 339
until_true 2 value_is autostart False || fail "autostart is $(value autostart)"
click_window 785 402
until_true 2 value_is notifications False || fail "notifications is $(value notifications)"
pass "parity: the switches for the session and the messages are saved"

page appearance
click_window 785 232
until_true 2 value_is motion False || fail "motion is $(value motion)"
arrow() { # Y COUNT: moves down in the list of a row
  click_window 675 "$1"
  sleep 0.4
  for _ in $(seq "$2"); do wtype -k Down -s 60; done
  wtype -s 100 -k Return -s 50
}
arrow 188 2
until_true 2 value_is icon_size 34 || value_is icon_size 40 || fail "icon_size is $(value icon_size)"
arrow 143 2
until_true 2 value_is appearance light || value_is appearance dark || fail "appearance is $(value appearance)"
shot appearance
pass "parity AC-18 motion $(value motion), icons $(value icon_size) px, colours $(value appearance)"
page about
shot about

[ "$(rest)" = "$before" ] || fail "other settings changed: $before -> $(rest)"
pass "AC-12 keys, providers, order and terminals stayed the same"

page general
click_window 675 214
type_text 2
dispatch "hl.dsp.window.close({ window = \"class:^sdich\$\" })"
until_true 2 value_is icon_never_in "['yad', 'Some-App2']" || fail "the list is $(value icon_never_in)"
pass "AC-12 text typed just before the window closes is saved"

sdich settings
until_true 5 title_active sdich || fail "the window did not open again"
sleep 1
page appearance
click_window 675 89
sleep 0.4
wtype -k Up -s 100 -k Return -s 50
until_true 2 value_is language vi || fail "language is $(value language)"
sleep 0.3
for name in general translation smart hotkeys appearance about; do
  page "$name"
  shot "vi-$name"
done
printf '%s' " " | wl-copy --primary
sdich selection
until_true 3 phase_is failed || fail "no message for an empty selection"
[ "$(popup_field text)" = "Bôi đen một đoạn chữ trước đã." ] || fail "message: $(popup_field text)"
pass "parity AC-16 the interface changes to Vietnamese without a restart"
