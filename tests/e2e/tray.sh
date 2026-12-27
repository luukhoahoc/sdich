#!/usr/bin/env bash
# foxtran-parity AC-19: the tray icon, its menu, and what happens without a tray.
source "$(dirname "$0")/lib.sh"
watcher="org.kde.StatusNotifierWatcher /StatusNotifierWatcher org.kde.StatusNotifierWatcher"
item() {
  busctl --user get-property $watcher RegisteredStatusNotifierItems | tr ' "' '\n\n' |
    grep -o "org[.a-zA-Z]*StatusNotifierItem-$(pid)-[0-9]*" | head -1
}
pid() { sdich status --json | jq .pid; }
has_item() { [ -n "$(item)" ]; }
menu() { # the labels with their ids: ID LABEL
  busctl --user --json=short -- call "$name" "$path" com.canonical.dbusmenu GetLayout iias 0 -1 0 |
    jq -r '.data[1][2][].data | select(.[1].label) | "\(.[0]) \(.[1].label.data)"'
}
is_checked() {
  busctl --user --json=short -- call "$name" "$path" com.canonical.dbusmenu GetLayout iias 0 -1 0 |
    jq -e --argjson on "$1" '[.data[1][2][].data[1]["toggle-state"].data // empty] == [$on]' >/dev/null
}
choose() {
  busctl --user call "$name" "$path" com.canonical.dbusmenu Event isvu \
    "$(menu | sed -n "s/^\([0-9]*\) $1\$/\1/p")" clicked i 0 0 >/dev/null
}
smart_is() { grep -A9 '^\[smart\]' "$SDICH_CONFIG_DIR/config.toml" | grep -qx "on = $1"; }
window_shows() { [ "$(sdich status --json | jq -r .window.tab)" = "$1" ]; }
noted() { grep -qx "$1" "$work/notes" 2>/dev/null; }
stopped() { ! kill -0 "$daemon" 2>/dev/null; }

until_true 5 has_item || fail "no tray icon: $(busctl --user get-property $watcher RegisteredStatusNotifierItems)"
name=$(item)
daemon=$(pid)
path=$(busctl --user get-property "$name" /StatusNotifierItem org.kde.StatusNotifierItem Menu | cut -d'"' -f2)
[ "$(menu | cut -d' ' -f2- | paste -sd,)" = "Open the window,Smart editing,Settings,Quit" ] || fail "menu: $(menu)"
is_checked 0 || fail "smart editing is checked at the start"
pass "AC-19 the tray icon is there with its menu"

choose "Smart editing"
until_true 2 smart_is true || fail "smart editing did not turn on"
until_true 2 is_checked 1 || fail "the menu does not show it"
until_true 2 noted "Smart editing is on" || fail "no message"
sdich smart off >/dev/null
until_true 2 is_checked 0 || fail "the menu does not follow the command line"
pass "AC-19 the menu turns smart editing on, and follows a change from outside"

choose "Open the window"
until_true 5 window_shows translate || fail "the window did not open"
choose Settings
until_true 5 window_shows settings || fail "the settings did not open"
pass "AC-19 the menu opens the window and the settings"

set_config notifications false
reload
rm "$work/notes"
choose Quit
until_true 3 stopped || fail "sdich still runs"
[ ! -e "$work/notes" ] || fail "a message although they are off: $(cat "$work/notes")"
if busctl --user get-property $watcher RegisteredStatusNotifierItems | grep -q -- "-$daemon-"; then fail "the icon stayed"; fi
pass "AC-19 Quit ends sdich and its icon, without a message when they are off"

DBUS_SESSION_BUS_ADDRESS=unix:path=$work/none sdich start >/dev/null
sdich status >/dev/null || fail "no daemon without a session bus"
sdich quit >/dev/null
cat >"$work/bus.conf" <<'XML' # a bus that starts no service
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
XML
dbus-run-session --config-file="$work/bus.conf" -- "$bin/sdich" start >/dev/null
sdich status >/dev/null || fail "no daemon without a tray"
pass "AC-19 without a tray sdich starts normally"
