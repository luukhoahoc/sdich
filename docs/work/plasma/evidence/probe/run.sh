cd "$(dirname "$0")"
R=$(mktemp -d $XDG_RUNTIME_DIR/kd-XXX); trap 'rm -rf $R' EXIT
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE XDG_RUNTIME_DIR=$R XDG_CONFIG_HOME=$PWD/cfg XDG_CURRENT_DESKTOP=KDE QT_FORCE_STDERR_LOGGING=1 timeout ${T:-80} dbus-run-session --config-file=bus.conf bash $1 2>&1 | grep -vE 'portal|dbus-daemon|^$'
