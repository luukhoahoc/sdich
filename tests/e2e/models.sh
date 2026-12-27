#!/usr/bin/env bash
# select-icon AC-9, AC-11: the model of a provider comes from its real list. Needs hypruse.
source "$(dirname "$0")/lib.sh"
field() { sdich status --json | jq -r ".window.providers.$1 // \"\""; }
models_are() { [ "$(field models)" = "$1" ]; }
chosen_is() { [ "$(field chosen)" = "$1" ]; }
saved() { sed -n 's/^model = "\(.*\)"$/\1/p' "$SDICH_CONFIG_DIR/config.toml"; }
saved_is() { [ "$(saved)" = "$1" ]; }
# The box with the keys found on this machine pushes the providers down.
at() { click_window "$1" $(($2 + 32 * ($(field found) - 3))); }
form() { at 731 293; } # opens or closes the form of the first provider
choose_model() { # types in the search field of the list and takes the first match
  at 453 388
  sleep 0.4
  type_text "$1"
  sleep 0.4
  shot "search-$1"
  wtype -s 100 -k Return -s 50
}
printf 'alpha-chat\nmock\nwhisper-9\nzeta-chat\n' >"$work/models"
sdich providers
until_true 5 title_active sdich || fail "the window is not active"
sleep 1
form
until_true 3 models_are ready || fail "the list is '$(field models)'"
chosen_is mock || fail "the list shows '$(field chosen)', the config has mock"
choose_model zeta
until_true 2 saved_is zeta-chat || fail "the config has '$(saved)'"
[ "$(request_for "With the chosen model" model)" = zeta-chat ] || fail "another model was used: $(requests)"
pass "AC-9 a model found by typing is saved and is in the next request"
choose_model whisper
sleep 0.5
saved_is zeta-chat || fail "a speech model could be chosen"
wtype -s 100 -k Escape -s 50
sleep 0.3
pass "AC-9 the list has no speech model"
choose_model automatic
until_true 2 saved_is "" || fail "the config still has '$(saved)'"
[ "$(request_for "With the automatic model" model)" = alpha-chat ] || fail "wrong automatic model: $(requests)"
pass "AC-10 Automatic uses the model shown in brackets"

form
sleep 0.4
echo 500 >"$work/models-status"
form
until_true 3 models_are "$(field models)" && sleep 1
case $(field models) in
none | loading | ready) fail "a broken list is shown as '$(field models)'" ;;
esac
pass "AC-11 the reason is shown: $(field models)"
shot failed
at 440 388
type_text "typed-by-hand"
sleep 0.2
at 779 388
until_true 2 saved_is typed-by-hand || fail "the config has '$(saved)'"
[ "$(request_for "With the typed model" model)" = typed-by-hand ] || fail "another model was used: $(requests)"
pass "AC-11 a typed model name is saved and used"
