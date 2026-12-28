cd ~/.hermes/cache/scratch/kde
export XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 XDG_MENU_PREFIX=plasma-
./kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket wayland-k >kwin.log 2>&1 &
sleep 4; export WAYLAND_DISPLAY=wayland-k
kactivitymanagerd >/dev/null 2>&1 || { /usr/lib/kactivitymanagerd >/dev/null 2>&1 & }
kbuildsycoca6 >/dev/null 2>&1
plasmashell >shell.log 2>&1 &
sleep 12
python3 av.py
spectacle -b -n -f -o $PWD/shell.png & sleep 6
kill $(jobs -p)
