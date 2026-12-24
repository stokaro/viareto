#!/bin/bash
# The native Evince of Ubuntu and the one from the snap store, on X11: which app does Viareto name, and which programs are on the way?
mkdir -p pics t/files; W=$PWD/t; F=$W/files; P=$PWD/pics; export DEBIAN_FRONTEND=noninteractive
echo 'Acquire::http::Timeout "20"; Acquire::Retries "3";' | sudo tee /etc/apt/apt.conf.d/99slow >/dev/null; timeout 300 sudo apt-get update -qq
timeout 900 sudo apt-get install -y -qq --no-install-recommends libgtk-4-dev libadwaita-1-dev desktop-file-utils evince xdotool x11-utils imagemagick xvfb openbox dbus-user-session apparmor-utils > t/apt.log 2>&1; tail -1 t/apt.log
(cargo build -q -p viareto -p viareto-cli > t/build.log 2>&1; echo "built $?" >> t/build.log) &
timeout 200 sudo snap install evince 2>&1 | tail -1; wait; tail -3 t/build.log
sudo loginctl enable-linger "$USER"; sleep 3; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
echo "PATH: $PATH"; ls -la /usr/bin/evince /snap/bin/evince; dpkg-query -W evince; sudo aa-status 2>/dev/null | grep -i evince
A=$HOME/.local/share/applications; mkdir -p "$A" "$HOME/.config" "$W/data"; export LIBGL_ALWAYS_SOFTWARE=1 VIARETO_DATA_DIR=$W/data DISPLAY=:77 XDG_SESSION_TYPE=x11
echo '{"welcomed":true}' > $W/data/memory.json; echo '{"schema_version":1,"history":{"keep":true},"links":{"expand":false},"primary":{"type":"browser","browser":"test-browser"}}' > $W/data/settings.json
printf '#!/bin/sh\necho "    opened: $*" >> %s/got.txt\n' $W > $W/b.sh; chmod +x $W/b.sh; printf '[Desktop Entry]\nType=Application\nName=Test\nExec=%s/b.sh %%u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' $W > $A/test-browser.desktop
python3 - $F <<'Y'
import sys
o = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Annots[4 0 R]>>", "<</Type/Annot/Subtype/Link/Rect[0 0 600 800]/Border[0 0 5]/A<</S/URI/URI(https://a.example/pdf)>>>>"]
out = "%PDF-1.4\n"; at = []
for i, x in enumerate(o): at.append(len(out)); out += f"{i+1} 0 obj{x}endobj\n"
t = len(out); out += "xref\n0 5\n0000000000 65535 f \n" + "".join(f"{p:010} 00000 n \n" for p in at) + f"trailer<</Size 5/Root 1 0 R>>\nstartxref\n{t}\n%%EOF"
open(sys.argv[1] + "/page.pdf", "w").write(out)
Y
Xvfb :77 -screen 0 1400x1000x24 >/dev/null 2>&1 & sleep 2; openbox >/dev/null 2>&1 & sleep 1
systemctl --user import-environment DISPLAY XDG_SESSION_TYPE VIARETO_DATA_DIR; dbus-update-activation-environment DISPLAY XDG_SESSION_TYPE VIARETO_DATA_DIR
update-desktop-database "$A"; target/debug/viareto-cli default-browser set; systemd-run --user -q --unit=app-com.stokaro.viareto@1.service --setenv=VIARETO_DATA_DIR=$VIARETO_DATA_DIR $PWD/target/debug/viareto --resident; sleep 4; touch $W/got.txt
way() { for i in $(seq 150); do for p in $(pgrep -x 'gio|xdg-open|snap|snapd' 2>/dev/null); do echo "      on the way: $(readlink /proc/$p/exe) $(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null | cut -c1-80) < $(ps -o comm= -p $(ps -o ppid= -p $p 2>/dev/null) 2>/dev/null) in $(sed 's#.*/##' /proc/$p/cgroup 2>/dev/null)"; done; sleep 0.05; done | sort -u | head -12; }
one() { local name=$1; shift; echo "  $name: $*"; local before; before=$(wc -l < $W/got.txt); systemd-run --user -q --unit="app-gnome-$(systemd-escape $name)-$RANDOM.scope" --scope "$@" >/dev/null 2>&1 & sleep 6
  local w; w=$(xdotool search --onlyvisible --name page.pdf | tail -1); [ -z "$w" ] && { echo "    no window"; return; }
  local p; p=$(xdotool getwindowpid $w); echo "    window: $(xprop -id $w WM_CLASS) pid $p $(sudo readlink /proc/$p/exe) in $(sed 's#.*/##' /proc/$p/cgroup)"; import -window root $P/$name.png
  xdotool windowactivate --sync $w; eval "$(xdotool getwindowgeometry --shell $w)"; sudo dmesg -C; way > $W/way.txt & local at; for at in 0.5 0.7; do xdotool mousemove 20 20; sleep 0.3; xdotool mousemove $((X + WIDTH / 2 - 9)) $(python3 -c "print(int($Y + $HEIGHT * $at))"); sleep 0.3; xdotool mousemove $((X + WIDTH / 2)) $(python3 -c "print(int($Y + $HEIGHT * $at))"); sleep 0.8; import -window root $P/$name-$at.png; xdotool mousedown 1; sleep 0.1; xdotool mouseup 1; sleep 3; done; cat $W/way.txt; sudo dmesg | grep -i 'apparmor="DENIED"' | grep -i evince | grep -o 'operation=.*' | cut -c1-250 | sort -u | head -12; tail -n +$((before + 1)) $W/got.txt
  python3 -c 'import json, sys; print("    source:", json.load(open(sys.argv[1]))["links"][0].get("source"))' $W/data/history.json; xdotool windowclose $w; sudo kill $p; sleep 2; }
systemctl --user --no-pager status app-com.stokaro.viareto@1.service 2>&1 | head -4; grep -c . "$A/com.stokaro.viareto.desktop"; grep DBus "$A/com.stokaro.viareto.desktop"
echo "  gio open"; gio open https://a.example/gio; sleep 3; cat $W/got.txt; ls $W/data
echo "== the profile"; grep -n 'x,\|x ->\|include\|dbus' /etc/apparmor.d/usr.bin.evince | cut -c1-140 | head -80; grep -rn 'dbus' /etc/apparmor.d/abstractions/dbus-session /etc/apparmor.d/abstractions/dbus-session-strict | head; ls /etc/apparmor.d/abstractions/ubuntu-browsers.d /etc/apparmor.d/local | head -30; grep -n 'x,\|x ->' /etc/apparmor.d/abstractions/ubuntu-browsers | head -40
CLI=$PWD/target/debug/viareto-cli
echo "== a path in the home folder, no bus"; one org.gnome.Evince /usr/bin/evince $F/page.pdf
again() { $CLI default-browser remove > /dev/null; systemctl --user stop app-com.stokaro.viareto@1.service; $1 default-browser set; grep 'Exec\|DBus' $A/com.stokaro.viareto.desktop; systemd-run --user -q --unit=app-com.stokaro.viareto@$RANDOM.service --setenv=VIARETO_DATA_DIR=$VIARETO_DATA_DIR $2 --resident; sleep 4; }
sudo cp target/debug/viareto target/debug/viareto-cli /usr/bin/
echo "== in /usr/bin, no bus"; again /usr/bin/viareto-cli /usr/bin/viareto; one org.gnome.Evince /usr/bin/evince $F/page.pdf; $CLI default-browser remove; pkill -x viareto
export XDG_CURRENT_DESKTOP=GNOME; systemctl --user import-environment XDG_CURRENT_DESKTOP; dbus-update-activation-environment XDG_CURRENT_DESKTOP; mkdir -p ~/.local/share/dbus-1/services
echo "== in the home folder, over the bus"; again $CLI $PWD/target/debug/viareto; one org.gnome.Evince /usr/bin/evince $F/page.pdf
echo "== over the bus, the application does not run"; pkill -x viareto; sleep 2; one org.gnome.Evince /usr/bin/evince $F/page.pdf
exit 0
