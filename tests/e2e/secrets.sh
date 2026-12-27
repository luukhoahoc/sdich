#!/usr/bin/env bash
# AC-20, AC-22: keys live only in the keyring, and logs hold no text. Uses the real keyring and
# deletes its own entry.
source "$(dirname "$0")/lib.sh"
key="sdich-e2e-$(date +%s)-FAKEKEY"
id=$(printf '%s' "$key" | sdich providers add mistral --json | jq -r .stored)
[ "$id" = "EKEY" ] || fail "add answered $id"
name=$(sdich providers list --json | jq -r '.providers[] | select(.id == "mistral") | .keys[0].id')
secret-tool search --all service sdich 2>&1 | grep -c "sdich-e2e-" | grep -qx 1 || fail "the key is not in the keyring"
output=$(for c in "providers list" "providers detect" "theme" "status"; do sdich $c --json; done)
translated=$(sdich translate --json "SENTINEL-SOURCE stays private")
[[ $translated == *SENTINEL-SOURCE* ]] || fail "no translation: $translated"
removed=$(sdich providers remove mistral "$name" --json)
if secret-tool search --all service sdich 2>&1 | grep -q "sdich-e2e-"; then fail "the key stayed in the keyring"; fi
if grep -rq "$key" "$SDICH_CONFIG_DIR" "$SDICH_STATE_DIR" <(echo "$output$removed"); then fail "the key leaked"; fi
pass "AC-20 the key was only in the keyring, and is deleted again"
[ -s "$SDICH_STATE_DIR/sdich.log" ] || fail "no log was written"
sed -i 's/^\[smart\.prompts\]$/&\nproofread = "SENTINEL-PROMPT"/' "$SDICH_CONFIG_DIR/config.toml"
grep -q SENTINEL "$SDICH_CONFIG_DIR/config.toml" || fail "the config has no place for a prompt"
reload
sdich settings
until_true 5 title_active sdich || fail "the settings did not open"
if sdich status --json | grep -q SENTINEL; then fail "a prompt in the status"; fi
if grep -rq SENTINEL "$SDICH_STATE_DIR"; then fail "text in the log"; fi
pass "AC-22 the log has $(wc -l <"$SDICH_STATE_DIR/sdich.log") line(s) and no text"
