#!/usr/bin/env bash
# AC-7, AC-8, AC-9: replacing works in a text field and refuses unsafe targets.
source "$(dirname "$0")/lib.sh"
finish() { # closes yad with its OK action and prints the text it held
  dispatch "hl.dsp.focus({ window = \"title:^sdich test $1\$\" })"
  sleep 0.2
  load_keys
  dispatch 'hl.dsp.send_shortcut({ mods = "CTRL", key = "Return" })'
  until_true 3 test -s "$work/$1.out" || fail "yad gave no text for $1"
  cat "$work/$1.out"
}

text="xin chào mọi người"
editor one "$text"
select_all "$text"
printf 'keep me' | wl-copy >/dev/null 2>&1
sdich replace
until_true 5 popup_gone || fail "not pasted: $(popup_field note)"
[ "$(wl-paste -n)" = "keep me" ] || fail "the clipboard became '$(wl-paste -n)'"
got=$(finish one)
[ "$got" = "[dịch] $text" ] || fail "the field holds '$got'"
pass "AC-7 exactly the selection was replaced, no Enter, clipboard kept"

# Not the text of the first case: that answer is cached and comes without the delay.
text="hẹn gặp lại bạn"
editor two "$text"
select_all "$text"
delay 2
sdich replace
editor other "another window"
until_true 5 phase_is done || fail "no translation"
sleep 0.5
[ "$(popup_field note)" = "not pasted: window changed" ] || fail "note: $(popup_field note)"
[ "$(finish two)" = "$text" ] || fail "the first window changed"
[ "$(finish other)" = "another window" ] || fail "the second window changed"
pass "AC-8 nothing was pasted after the focus moved"
sdich close
delay 0

printf 'xin chào' | wl-copy --primary >/dev/null 2>&1
kitty --title "sdich test term" sh -c "cat >$work/term.out" >/dev/null 2>&1 &
until_true 8 title_active "sdich test term" || fail "kitty did not open"
sleep 0.5
printf 'xin chào' | wl-copy --primary >/dev/null 2>&1
sdich replace
until_true 5 phase_is done || fail "no popup for the terminal"
sleep 0.5
[ "$(popup_field note)" = "not pasted: terminal" ] || fail "note: $(popup_field note)"
[ ! -s "$work/term.out" ] || fail "text reached the terminal"
pass "AC-9 a terminal gets the popup and no paste"
