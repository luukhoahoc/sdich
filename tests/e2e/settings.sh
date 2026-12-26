#!/usr/bin/env bash
# select-icon AC-12: each setting is saved at once and works without a restart. Needs hypruse.
source "$(dirname "$0")/lib.sh"
config=$SDICH_CONFIG_DIR/config.toml
# What the config says, without the fields named in the arguments.
value() { python3 -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb")).get(sys.argv[2]))' "$config" "$1"; }
value_is() { [ "$(value "$1")" = "$2" ]; }
rest() {
  python3 - "$config" <<'PY'
import json, sys, tomllib
config = tomllib.load(open(sys.argv[1], "rb"))
for changed in ("target", "second", "icon", "icon_never_in", "ocr_lang"):
    config.pop(changed, None)
print(json.dumps(config, sort_keys=True))
PY
}
pick() { # ROW TEXT: chooses a language in the drop-down of a row
  click_window 675 "$1"
  sleep 0.4
  type_text "$2"
  sleep 0.4
  wtype -s 100 -k Return -s 50
}
has_watcher() { pgrep -P "$daemon" -x wl-paste >/dev/null; }
has_no_watcher() { ! has_watcher; }

# Two language packs, whatever this machine has.
mkdir "$work/bin"
printf '#!/bin/sh\necho "List of available languages (3):"\nprintf "eng\\nosd\\nvie\\n"\n' >"$work/bin/tesseract"
chmod +x "$work/bin/tesseract"
export PATH=$work/bin:$PATH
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

pick 78 japan
until_true 2 value_is target ja || fail "target is $(value target)"
request_for "Into another language" prompt | grep -q Japanese || fail "the request does not ask for Japanese: $(requests)"
pass "AC-12 the target language is saved and used"
pick 133 japan
until_true 2 value_is second ja || fail "second is $(value second)"
value_is target en || fail "both languages are $(value target)"
pass "AC-12 the same second language swaps the two"

has_watcher || fail "no watcher at the start"
click_window 675 259
type_text "yad, Some-App"
until_true 3 value_is icon_never_in "['yad', 'Some-App']" || fail "the list is $(value icon_never_in)"
pass "AC-12 the list of apps is saved while typing"
click_window 773 322
until_true 2 value_is ocr_lang eng+vie || fail "ocr_lang is $(value ocr_lang)"
pass "AC-12 a second OCR language is saved"
shot settings
click_window 785 196
until_true 2 value_is icon False || fail "icon is $(value icon)"
until_true 2 has_no_watcher || fail "the watcher still runs"
click_window 785 196
until_true 2 value_is icon True || fail "icon is $(value icon)"
until_true 2 has_watcher || fail "the watcher did not come back"
pass "AC-12 the icon switch starts and stops the watcher"
[ "$(rest)" = "$before" ] || fail "other settings changed: $before -> $(rest)"
pass "AC-12 keys, providers, order and terminals stayed the same"

click_window 675 259
type_text 2
dispatch "hl.dsp.window.close({ window = \"class:^sdich\$\" })"
until_true 2 value_is icon_never_in "['yad', 'Some-App2']" || fail "the list is $(value icon_never_in)"
pass "AC-12 text typed just before the window closes is saved"
