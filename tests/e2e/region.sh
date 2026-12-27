#!/usr/bin/env bash
# AC-13 without the hand: a stub answers for slurp, the rest is real (grim, tesseract, popup).
source "$(dirname "$0")/lib.sh"
sdich quit
mkdir -p "$work/bin"
yad --title="sdich test image" --picture --size=orig --filename="$root/fixtures/ocr/en-paragraph.png" \
  --width=760 --height=300 --no-buttons >/dev/null 2>&1 &
until_true 5 title_active "sdich test image" || fail "the image did not open"
sleep 0.5
area=$(hyprctl activewindow -j | jq -r '"\(.at[0]),\(.at[1]) \(.size[0])x\(.size[1])"')
printf '#!/bin/sh\necho "%s"\n' "$area" >"$work/bin/slurp"
chmod +x "$work/bin/slurp"
PATH="$work/bin:$PATH" sdich ocr
until_true 8 phase_is done || fail "no translation: $(sdich status --json)"
[[ $(popup_field source) == *"Small tools outlast large ones."* ]] || fail "read: $(popup_field source)"
[[ $(popup_field text) == "[dịch] "* ]] || fail "wrong translation"
pass "AC-13 the region was read and translated"
if compgen -G "$XDG_RUNTIME_DIR/sdich-region-*" >/dev/null; then fail "the picture was not deleted"; fi
pass "the picture was deleted"
[ -z "${SHOT:-}" ] || { sleep 0.3; grim "$SHOT-ocr.png"; }
