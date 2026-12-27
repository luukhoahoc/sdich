#!/usr/bin/env bash
# foxtran-parity AC-4 to AC-7: smart editing and "Replace into".
source "$(dirname "$0")/lib.sh"
config=$SDICH_CONFIG_DIR/config.toml
last() { requests | tail -1 | jq -r "$1"; }
field() { # opens a text field with TEXT selected
  editor "$1" "$2"
  select_all "$2"
}
# Google has no address for a test, so a request to it would leave this machine. It stays off.

field one "mai tui gửi file nha"
sdich selection
until_true 3 phase_is done
plain=$(last .prompt)
[[ "$plain" == *"translation engine"* ]] || fail "reading sent: $plain"
sdich close
sdich smart on | grep -q on || fail "smart editing is not on"
sdich selection
until_true 3 phase_is done
[ "$(last .prompt)" = "$plain" ] || fail "reading uses smart editing"
sdich close
sdich replace
until_true 5 popup_is replaced true || fail "not replaced: $(sdich status --json)"
popup_is edited true || fail "the popup does not say that the text was edited"
shot edited
prompt=$(last .prompt)
for part in "Correct spelling" "Tone: natural" "written in English"; do
  [[ "$prompt" == *"$part"* ]] || fail "'$part' is not in: $prompt"
done
pass "AC-4 a replace sends style, tone and language, and reading does not"
sdich close

sed -i 's/^style = .*/style = "rewrite"/; s/^tone = .*/tone = "formal"/' "$config"
sed -i 's/^\[smart.prompts\]/&\nrewrite = "Only make it rhyme."/' "$config"
sdich quit
sleep 0.5
sdich start >/dev/null
field two "hẹn gặp lại sau"
sdich replace
until_true 5 popup_is replaced true || fail "not replaced: $(sdich status --json)"
[[ "$(last .prompt)" == *"Only make it rhyme."*"Tone: formal"* ]] || fail "sent: $(last .prompt)"
sdich close
sed -i 's/^style = .*/style = "proofread"/' "$config"
reload
field three "chúc ngủ ngon nha"
sdich replace
until_true 5 popup_is replaced true
[[ "$(last .prompt)" == *"Correct spelling"* ]] || fail "the edited prompt leaked: $(last .prompt)"
sdich close
pass "AC-6 an edited prompt belongs to one style and survives a restart"

sed -i '1i replace_into = "en"' "$config"
reload
field four "he go to school yesterday"
sdich replace
until_true 5 popup_is replaced true || fail "not replaced: $(sdich status --json)"
[[ "$(last .prompt)" == *"written in English"* ]] || fail "sent: $(last .prompt)"
sdich close
sdich smart off >/dev/null
# Long enough to be surely English. The mock changes every text, so a guess would be pasted.
field five "she have two cat and they was sleeping in the garden when we come back from the market"
sdich replace
until_true 5 phase_is done
[ "$(popup_field note)" = "Not pasted: the text is already in English." ] || fail "note: $(popup_field note)"
[ "$(popup_field replaced)" != true ] || fail "pasted"
shot already
sdich close
pass "AC-7 English text is corrected with smart editing and left alone without it"

sdich smart on >/dev/null
echo 503 >"$work/status"
field six "trời hôm nay đẹp quá"
sdich replace
until_true 5 phase_is failed || fail "no failure: $(sdich status --json)"
[ "$(popup_field replaced)" != true ] || fail "pasted"
sdich close
pass "AC-5 nothing is pasted when no AI provider answers"
