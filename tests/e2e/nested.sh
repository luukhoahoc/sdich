#!/usr/bin/env bash
# nested.sh [TEST...]: runs tests, or all of them, in a Hyprland of their own. It is a window on
# workspace 95, so the pointer, the clipboard and the hotkeys of the desktop stay free. Do not open
# that workspace meanwhile: the real pointer and focus then enter the window and tests fail.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
all=(selection placement latency replace input buttons theme region secrets lifecycle icon models
  settings click-outside popup smart hotkeys tray)
[ $# -gt 0 ] || set -- "${all[@]}"

outer=$XDG_RUNTIME_DIR
export DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:-unix:path=$outer/bus}
export HYPRLAND_INSTANCE_SIGNATURE=${HYPRLAND_INSTANCE_SIGNATURE:-$(ls -t "$outer/hypr" | head -1)}
inner=$(mktemp -d "$outer/sd-XXX") # short: a socket path has at most 107 bytes
mkdir "$inner/config" "$inner/bin"
# wtype has a keymap of its own, so a bind must match the letter and not the place of the key.
cat >"$inner/config/hyprland.lua" <<LUA
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = 1 })
hl.config({ animations = { enabled = false }, misc = { disable_hyprland_logo = true, disable_splash_rendering = true }, general = { gaps_in = 0, gaps_out = 0 }, input = { resolve_binds_by_sym = true } })
hl.layer_rule({ match = { namespace = "^sdich-(popup|icon|tip)$" }, no_anim = true })
hl.window_rule({ match = { class = "^sdich$" }, float = true, center = true })
hl.window_rule({ match = { title = "^sdich test" }, float = true })
hl.bind("SUPER + CTRL + E", hl.dsp.exec_cmd("true"), { description = "Emojis" })
-- hotkeys.sh writes this one.
pcall(dofile, "$inner/config/sdich.lua")
LUA

pid=
stop() {
  [ -z "$pid" ] || kill "$pid" 2>/dev/null || true
  sleep 0.5
  rm -rf "$inner"
}
trap stop EXIT
hyprctl eval 'hl.window_rule({ name = "sdich-nested", match = { class = "^aquamarine$" }, render_unfocused = true, no_initial_focus = true })' >/dev/null
hypruse launch --workspace 95 -- env -u HYPRLAND_INSTANCE_SIGNATURE \
  XDG_RUNTIME_DIR="$inner" WAYLAND_DISPLAY="$outer/${WAYLAND_DISPLAY:-wayland-1}" PATH="$inner/bin:$PATH" \
  HYPRLAND_NO_SD_VARS=1 HYPRLAND_NO_SD_NOTIFY=1 HYPRLAND_NO_SD_TARGET=1 HYPRLAND_NO_CRASHREPORTER=1 \
  Hyprland --config "$inner/config/hyprland.lua" >/dev/null
for _ in $(seq 100); do
  pid=$(pgrep -f "^Hyprland --config $inner/" || true)
  [ -n "$pid" ] && [ -S "$inner/wayland-1" ] && [ -n "$(ls "$inner/hypr" 2>/dev/null)" ] && break
  sleep 0.1
done
[ -S "$inner/wayland-1" ] || { echo "the nested Hyprland did not start" >&2; exit 1; }
sleep 1

export XDG_RUNTIME_DIR=$inner WAYLAND_DISPLAY=wayland-1 SDICH_NESTED=$inner
HYPRLAND_INSTANCE_SIGNATURE=$(ls -t "$inner/hypr" | head -1)
unset SDICH_CONFIG_DIR SDICH_STATE_DIR SDICH_SOCKET SDICH_THEME_DIR SDICH_HYPR_DIR
failed=()
for name; do
  echo "== $name"
  timeout 240 "$here/$name.sh" || failed+=("$name")
done
[ ${#failed[@]} -eq 0 ] || { echo "failed: ${failed[*]}" >&2; exit 1; }
