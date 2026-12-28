#!/usr/bin/env bash
# foxtran-parity AC-9 to AC-11: original text, languages, pin and retry in the popup.
source "$(dirname "$0")/lib.sh"
choose() {
  printf '%s' "$1" | wl-copy --primary >/dev/null 2>&1
  sleep 0.2
}
saved() { sed -n "s/^$1 = //p" "$SDICH_CONFIG_DIR/config.toml"; }
status() { echo "$1" >"$work/status"; }
setsid sleep 0
pointer 400 200

text="The best tools disappear."
choose "$text"
sdich selection
until_true 3 phase_is done || fail "no translation: $(sdich status --json)"
popup_is source "$text" || fail "the original is '$(popup_field source)'"
popup_is target vi || fail "target: $(popup_field target)"
shot popup
click_popup 90 24
until_true 1 popup_is languages true || fail "the list did not open"
shot languages
before=$(popup)
# The second row holds Chinese on the left.
click_popup 60 128
until_true 3 popup_is target zh || fail "target: $(popup_field target)"
until_true 3 phase_is done
requests | tail -1 | jq -e --arg text "$text" \
  '.text == $text and (.prompt | contains("Chinese (Simplified)"))' >/dev/null ||
  fail "the last request: $(requests | tail -1)"
until_true 2 grep -q '"zh"' "$SDICH_CONFIG_DIR/config.toml" || fail "the language is not remembered"
[ "$(saved target)$(saved second)" = '"vi""en"' ] || fail "the settings changed"
sdich close
until_true 1 popup_gone
choose "Another text."
sdich selection
until_true 3 phase_is done
popup_is target vi || fail "the picked language stayed for the next text"
pass "AC-9 the popup shows the original, and a picked language counts for that text only"

click_popup -46 24
until_true 1 popup_is pinned true || fail "not pinned"
read -r x y < <(popup | jq -r '.[0] | "\(.x) \(.y)"')
pointer 1000 500
click $(hyprctl monitors -j | jq -r '.[] | select(.focused) | "\(.x + 1000) \(.y + 500)"')
sleep 0.5
popup_there || fail "a click outside closed the pinned popup"
choose "The next text."
sdich selection
until_true 3 popup_is source "The next text." || fail "source: $(popup_field source)"
until_true 3 phase_is done
[ "$(popup | jq -r 'length, .[0].x, .[0].y' | xargs)" = "1 $x $y" ] || fail "the popup moved: $(popup)"
pass "AC-10 a pinned popup stays after a click outside and takes the next text"
click_popup -46 24
until_true 1 popup_is pinned false || fail "still pinned"
click $(hyprctl monitors -j | jq -r '.[] | select(.focused) | "\(.x + 1000) \(.y + 500)"')
until_true 2 popup_gone || fail "the popup stayed after it was unpinned"

status 503
choose "Nobody answers this."
sdich selection
until_true 3 phase_is failed || fail "no failure: $(sdich status --json)"
[[ "$(popup_field text)" == *"server error (503)"* ]] || fail "reason: $(popup_field text)"
shot failed
status 200
click_popup 50 -28
until_true 3 phase_is done || fail "the retry gave: $(sdich status --json)"
popup_is source "Nobody answers this." || fail "the retry changed the text"
pass "AC-11 a retry asks the resting provider again"

sdich close
until_true 1 popup_gone
sed -i 's/^chain = .*/chain = ["custom", "ollama"]/' "$SDICH_CONFIG_DIR/config.toml"
printf '[providers.ollama]\nbase_url = "http://127.0.0.1:%s"\nmodel = "second"\n' "$port" >>"$SDICH_CONFIG_DIR/config.toml"
reload
choose "Pick who translates this."
sdich selection
until_true 3 phase_is done || fail "no translation: $(sdich status --json)"
popup_is provider custom || fail "provider: $(popup_field provider)"
click_popup 205 24
until_true 1 popup_is providers true || fail "the list of providers did not open"
shot providers
click_popup 60 108
until_true 3 popup_is provider ollama || fail "provider: $(popup_field provider)"
[ "$(requests | tail -1 | jq -r .model)" = second ] || fail "the last request: $(requests | tail -1)"
shot picked
sdich close
until_true 1 popup_gone
choose "And the one after it."
sdich selection
until_true 3 phase_is done
popup_is provider custom || fail "the picked provider stayed for the next text"
grep -q '^chain = \["custom", "ollama"\]' "$SDICH_CONFIG_DIR/config.toml" || fail "the order changed"
pass "a provider picked in the popup counts for that text only"
