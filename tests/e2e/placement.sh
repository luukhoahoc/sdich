#!/usr/bin/env bash
# AC-3: the popup is near the pointer and whole on the screen, also at the edges.
source "$(dirname "$0")/lib.sh"
text="An idle window draws nothing."
editor place "$text"
select_all "$text"
read -r mx my mw mh < <(hyprctl monitors -j |
  jq -r '.[] | select(.focused) | "\(.x) \(.y) \(.width / .scale | floor) \(.height / .scale | floor)"')
for at in "700 400" "$((mw - 10)) 400" "700 $((mh - 10))" "$((mw - 10)) $((mh - 10))" "10 40"; do
  read -r px py <<<"$at"
  pointer "$px" "$py"
  sdich selection
  until_true 3 phase_is done || fail "no translation at $at"
  sleep 0.3
  popup | jq -e --argjson px "$((mx + px))" --argjson py "$((my + py))" \
    --argjson mx "$mx" --argjson my "$my" --argjson mw "$mw" --argjson mh "$mh" '
    def abs: if . < 0 then -. else . end;
    .[0] as $p
    | ([($p.x - $px | abs), ($p.x + $p.w - $px | abs)] | min) as $dx
    | ([($p.y - $py | abs), ($p.y + $p.h - $py | abs)] | min) as $dy
    | ($dx * $dx + $dy * $dy | sqrt) <= 24
      and $p.x >= $mx and $p.y >= $my
      and $p.x + $p.w <= $mx + $mw and $p.y + $p.h <= $my + $mh' >/dev/null ||
    fail "bad place for pointer $at: $(popup)"
  pass "AC-3 pointer $at: $(popup | jq -c '.[0] | [.x, .y, .w, .h]')"
  sdich close
  until_true 1 popup_gone
done
