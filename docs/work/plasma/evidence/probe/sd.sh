cd "$(dirname "$0")"
B=../../../../../target/release
[ -e kwin_wayland ] || cp /usr/bin/kwin_wayland . # without its capability, which hides the session bus
./kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket wayland-k >kwin.log 2>&1 &
for i in $(seq 60); do [ -S $XDG_RUNTIME_DIR/wayland-k ] && break; sleep 0.2; done; sleep 2
export WAYLAND_DISPLAY=wayland-k QT_QPA_PLATFORM=wayland GDK_BACKEND=wayland
export SDICH_CONFIG_DIR=$PWD/sc SDICH_STATE_DIR=$PWD/ss SDICH_SOCKET=$XDG_RUNTIME_DIR/s.sock HYPRLAND_INSTANCE_SIGNATURE=kde
rm -rf sc ss; mkdir -p sc; printf 'language = "vi"\nappearance = "dark"\n' > sc/config.toml
python3 hypr.py & sleep 0.5
yad --entry --width 500 --title "sdich test" --entry-text "The best tools disappear." > typed.txt & Y=$!
echo started; sleep 2; python3 fake.py 29 30; sleep 0.5; echo "primary: $(timeout 2 wl-paste --primary -n)"
echo -n "copied before" | wl-copy
$B/sdich start; sleep 1
S=$(date +%s%3N); $B/sdich selection; echo "asked $(( $(date +%s%3N)-S )) ms"; sleep 3; $B/sdich --json status
timeout 8 spectacle -b -n -f -o $PWD/popup.png; sleep 2
$B/sdich close; sleep 0.5; $B/sdich replace; echo rc=$?; sleep 3; $B/sdich --json status | head -c 600; echo
timeout 8 spectacle -b -n -f -o $PWD/replaced.png; sleep 2
python3 fake.py 28; sleep 1; echo "typed: $(cat typed.txt)"; echo "clipboard: $(timeout 2 wl-paste -n)"
cat ss/sdich.log | tail; $B/sdich quit
kill $(jobs -p) 2>/dev/null
