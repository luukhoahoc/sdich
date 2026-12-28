cd ~/.hermes/cache/scratch/kde
export XDG_DATA_HOME=$PWD/data
./kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket wayland-k >kwin.log 2>&1 &
sleep 4; export WAYLAND_DISPLAY=wayland-k QT_QPA_PLATFORM=wayland GDK_BACKEND=wayland XDG_SESSION_TYPE=wayland
busctl --user call org.kde.KWin /Effects org.kde.kwin.Effects loadEffect s sdichprobe
yad --entry --entry-text "hi there" >/dev/null & sleep 2
python3 kwin.py move 300 200
timeout 5 busctl --user monitor --match "interface='org.sdich.Probe'" > back.txt 2>&1 & sleep 1
S=$(date +%s%3N)
R=$(busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting loadScript ss $PWD/ask.js sdich-ask); echo "load $R"
busctl --user call org.kde.KWin /Scripting/Script${R#i } org.kde.kwin.Script run; echo "run rc=$? $(( $(date +%s%3N)-S )) ms"
sleep 1; busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting unloadScript s sdich-ask
grep -m1 STRING back.txt
echo "== spectacle region"
rm -f reg.png; S=$(date +%s%3N); spectacle -r -b -n -o $PWD/reg.png >spec.log 2>&1 & SP=$!
sleep 4
python3 - <<'P'
import sys,time; sys.path.insert(0,'.')
from kwin import Fake
f=Fake(); f.move(200,150); time.sleep(.2); f.button(True); 
for i in range(10): f.move(200+i*30,150+i*20); time.sleep(.03)
f.button(False); time.sleep(.5)
import os; print("after drag", os.path.exists('reg.png'))
f.keys(28); time.sleep(2); print("after Enter", os.path.exists('reg.png'))
P
kill -0 $SP 2>/dev/null && echo "spectacle still runs"
kill $(jobs -p) 2>/dev/null
