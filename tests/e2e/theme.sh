#!/usr/bin/env bash
# AC-23: an open window follows the Omarchy theme.
source "$(dirname "$0")/lib.sh"
colours() { printf 'mode = "%s"\naccent = "%s"\nbackground = "%s"\nforeground = "%s"\n' "$@" >"$SDICH_THEME_DIR/colors.toml"; }
middle() { # colour of the pixel at the middle of the window's empty header
  local at
  at=$(hyprctl clients -j | jq -r '.[] | select(.title == "sdich") | "\(.at[0] + (.size[0] / 2 | floor)),\(.at[1] + 12) 1x1"')
  grim -g "$at" -t ppm - | tail -c 3 | od -An -tx1 | tr -d ' \n'
}
is_colour() { [ "$(middle)" = "$1" ]; }
colours dark "#89b4fa" "#1e1e2e" "#cdd6f4"
[ "$(sdich theme --json | jq -r .palette.background)" = "#1e1e2e" ] || fail "theme --json"
sdich input
until_true 5 title_active sdich || fail "the window is not active"
until_true 3 is_colour 1e1e2e || fail "the window has $(middle)"
colours light "#1e66f5" "#eff1f5" "#4c4f69"
start=$(date +%s%N)
until_true 2 is_colour eff1f5 || fail "still $(middle) after 2 s"
pass "AC-23 the open window changed colours after $((($(date +%s%N) - start) / 1000000)) ms"
