#!/bin/bash
# The app that the real Viareto names for links from real apps, on GNOME (Wayland) or Plasma (X11), both with systemd.
. /etc/os-release; HALF=$1; echo "== $PRETTY_NAME, $HALF"; mkdir -p pics t/files; W=$PWD/t; F=$W/files; P=$PWD/pics; export DEBIAN_FRONTEND=noninteractive
echo 'Acquire::http::Timeout "20"; Acquire::https::Timeout "20"; Acquire::Retries "3";' | sudo tee /etc/apt/apt.conf.d/99slow >/dev/null; timeout 300 sudo apt-get update -qq; COMMON="libgtk-4-dev libadwaita-1-dev adwaita-icon-theme desktop-file-utils evince libreoffice-writer xdotool x11-utils imagemagick python3-gi wget dbus-user-session flatpak xdg-desktop-portal"
if [ $HALF = gnome ]; then sudo apt-get install -y -qq $COMMON gnome-shell gnome-terminal nautilus libreoffice-gtk3 xdg-desktop-portal-gnome xdg-desktop-portal-gtk gnome-session-bin > t/apt.log 2>&1
else timeout 900 sudo apt-get install -y -qq --no-install-recommends $COMMON kwin-x11 plasma-workspace kde-cli-tools konsole okular dolphin libreoffice-kf5 xdg-desktop-portal-kde xvfb > t/apt.log 2>&1; fi; tail -1 t/apt.log
(cargo build -q -p viareto -p viareto-cli > t/build.log 2>&1; echo "built $?" >> t/build.log) & 
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0
wget -q -O t/tb.tar.xz 'https://download.mozilla.org/?product=thunderbird-esr-latest-ssl&os=linux64&lang=en-US' && sudo tar -xf t/tb.tar.xz -C /opt && ls /opt/thunderbird/thunderbird
wget -q -O t/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb && sudo apt-get install -y -qq ./t/slack.deb > t/slack.log 2>&1; ls /usr/share/applications/slack.desktop
timeout 200 sudo snap install evince 2>&1 | tail -1; timeout 200 sudo snap install telegram-desktop 2>&1 | tail -1
sudo flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo; timeout 300 sudo flatpak install -y --noninteractive flathub org.gnome.Evince > t/flatpak.log 2>&1; tail -1 t/flatpak.log
wait; tail -3 t/build.log
sudo loginctl enable-linger "$USER"; sleep 3; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
sudo rm -rf /run/user/$(id -u)/dconf
A=$HOME/.local/share/applications; mkdir -p "$A" "$HOME/.config" "$W/data"; export LIBGL_ALWAYS_SOFTWARE=1 VIARETO_DATA_DIR=$W/data
echo '{"welcomed":true}' > $W/data/memory.json; echo '{"schema_version":1,"history":{"keep":true},"links":{"expand":false},"primary":{"type":"browser","browser":"test-browser"},"alternative":{"type":"browser","browser":"test-other"}}' > $W/data/settings.json
for b in browser other; do printf '#!/bin/sh\necho "    opened in %s: $*" >> %s/got.txt\n' $b $W > $W/$b.sh; chmod +x $W/$b.sh; printf '[Desktop Entry]\nType=Application\nName=Test %s\nExec=%s/%s.sh %%u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' $b $W $b > $A/test-$b.desktop; done
page() { python3 -c 'import sys; print("<html><body>" + "".join("<p><a href=\"%s\" style=\"font-size:40px\">A long line of text that is one link, from the left to the right side of the page</a></p>" % sys.argv[1] for _ in range(20)) + "</body></html>")' "$1"; }
page https://a.example/office > $F/office.html
python3 - $F <<'Y'
import sys
objects = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Annots[4 0 R]>>", "<</Type/Annot/Subtype/Link/Rect[0 0 600 800]/Border[0 0 5]/A<</S/URI/URI(https://a.example/pdf)>>>>"]
out = "%PDF-1.4\n"; places = []
for i, o in enumerate(objects): places.append(len(out)); out += f"{i+1} 0 obj{o}endobj\n"
table = len(out); out += "xref\n0 5\n0000000000 65535 f \n" + "".join(f"{p:010} 00000 n \n" for p in places) + f"trailer<</Size 5/Root 1 0 R>>\nstartxref\n{table}\n%%EOF"
open(sys.argv[1] + "/page.pdf", "w").write(out)
Y
{ printf 'From: A <a@a.example>\nTo: B <b@b.example>\nSubject: Links\nDate: Thu, 24 Dec 2026 10:00:00 +0000\nMessage-ID: <1@a.example>\nMIME-Version: 1.0\nContent-Type: text/html; charset=utf-8\n\n'; page https://a.example/mail; } > $F/mail.eml
printf '#!/bin/sh\nclear; for i in $(seq 40); do echo "https://a.example/terminal/a/long/address/that/is/easy/to/hit/with/the/pointer"; done; sleep 600\n' > $F/lines.sh
printf '#!/bin/sh\nsleep 1; xdg-open https://a.example/xdg-open-in-terminal; sleep 600\n' > $F/open.sh; chmod +x $F/*.sh


printf '#!/bin/sh\nclear; for i in $(seq 40); do echo "https://a.example/terminal/a/long/address/that/is/easy/to/hit/with/the/pointer"; done; sleep 600\n' > $F/lines.sh
printf '#!/bin/sh\nsleep 2; xdg-open https://a.example/xdg-open-in-terminal; sleep 600\n' > $F/open.sh; chmod +x $F/*.sh; cp $F/page.pdf $F/snap.pdf; cp $F/page.pdf $F/flatpak.pdf
touch $W/got.txt; SEEN=0; n=0
new() { sleep ${1:-4}; tail -n +$((SEEN + 1)) $W/got.txt; local l; l=$(wc -l < $W/got.txt); [ $l = $SEEN ] && { echo "    got nothing"; return 1; }; SEEN=$l; python3 - $W/data/history.json <<'Y'
import json, sys
e = json.load(open(sys.argv[1]))["links"][0]; s = e.get("source"); print("    source:", s and (s["confidence"], s["id"], s["name"]), e["link"][:50])
Y
}
vars="XDG_CURRENT_DESKTOP XDG_SESSION_TYPE LIBGL_ALWAYS_SOFTWARE VIARETO_DATA_DIR"
CLI=$PWD/target/debug/viareto-cli
sandboxed() { printf '[Desktop Entry]\nType=Application\nName=Flatpak Evince\nExec=flatpak run --file-forwarding org.gnome.Evince @@ %s/flatpak.pdf @@\n' "$F" > "$A/flatpak-try.desktop"; }
if [ $HALF = gnome ]; then
  gsettings set org.gnome.shell welcome-dialog-last-shown-version 99; gsettings set org.gnome.desktop.interface enable-animations false
  export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=gnome; systemctl --user import-environment $vars
  gn() { python3 probe/gn.py "$@"; }
  desk() { systemctl --user is-active -q desk && return; echo "  (the desktop starts)"; systemctl --user reset-failed desk 2>/dev/null; systemd-run --user -q --unit=desk gnome-shell --headless --virtual-monitor 1400x1000 --unsafe-mode --wayland-display wayland-9; sleep 12; gn eval 'Main.overview.hide()' > /dev/null; systemctl --user start xdg-desktop-portal 2>&1 | tail -1; }
  desk; export WAYLAND_DISPLAY=wayland-9 DISPLAY=:0; systemctl --user import-environment WAYLAND_DISPLAY DISPLAY; dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY $vars
  start() { local id=$1 name=$2; shift 2; printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s\n' "$name" "$*" > "$A/$id.desktop"; sleep 2; gn eval "imports.gi.Shell.AppSystem.get_default().lookup_app('$id.desktop').launch(0, -1, 0)" > /dev/null; }
  at() { local i r; for i in $(seq 45); do r=$(gn eval "(() => { const w = global.get_window_actors().map(a => a.meta_window).find(w => (w.get_title() || '').includes('$1')); if (!w) return 'none'; w.activate(global.get_current_time()); const r = w.get_frame_rect(); return Math.round(r.x + r.width * $2) + ' ' + Math.round(r.y + r.height * $3); })()" | grep -o '[0-9]\+ [0-9]\+' | head -1); [ -n "$r" ] && { echo "$r"; return; }; sleep 2; done; }
  shot() { gn shot "$1"; }; press() { python3 probe/gnclick.py $1 $2 $3; }
  titles() { gn eval 'JSON.stringify(global.get_window_actors().map(a => a.meta_window.get_title()))' | cut -c1-300; }
  close() { gn eval 'global.get_window_actors().map(a => a.meta_window).forEach(w => w.delete(global.get_current_time()))' > /dev/null; sleep 3; }
  terminal() { echo gnome-terminal -- $1; }
else
  export DISPLAY=:77 XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=5 XDG_SESSION_TYPE=x11 XDG_MENU_PREFIX=plasma- KDE_APPLICATIONS_AS_SERVICE=1 QT_QPA_PLATFORM=xcb
  Xvfb :77 -screen 0 1400x1000x24 >/dev/null 2>&1 & sleep 2; mkdir -p ~/.config; printf '[Wallet]\nEnabled=false\n' > ~/.config/kwalletrc
  systemctl --user import-environment DISPLAY KDE_FULL_SESSION KDE_SESSION_VERSION XDG_MENU_PREFIX KDE_APPLICATIONS_AS_SERVICE QT_QPA_PLATFORM $vars; dbus-update-activation-environment --all
  kwin_x11 >t/kwin.log 2>&1 & sleep 4; plasmashell >t/shell.log 2>&1 & kded5 >/dev/null 2>&1 & sleep 8
  desk() { :; }
  start() { local id=$1 name=$2; shift 2; [ -e "$A/$id.desktop" ] || [ -e "/usr/share/applications/$id.desktop" ] || printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s\n' "$name" "$*" > "$A/$id.desktop"; systemd-run --user -q --unit="app-$(systemd-escape "$id")@$RANDOM$RANDOM.service" "$@"; }
  at() { local i w; for i in $(seq 20); do w=$(xdotool search --onlyvisible --name "$1" 2>/dev/null | tail -1); [ -n "$w" ] && { xdotool windowactivate --sync $w 2>/dev/null; eval "$(xdotool getwindowgeometry --shell $w)"; python3 -c "print(int($X + $WIDTH * $2), int($Y + $HEIGHT * $3))"; return; }; sleep 2; done; }
  shot() { import -window root "$1"; }
  press() { local key=$3; [ $key = - ] || xdotool keydown $key; xdotool mousemove $(($1 - 4)) $2; sleep 0.3; xdotool mousemove $1 $2; sleep 0.4; xdotool click 1; sleep 1; [ $key = - ] || xdotool keyup $key; }
  titles() { for w in $(xdotool search --onlyvisible --name . 2>/dev/null); do xdotool getwindowname $w; done | sort -u | tr '\n' ';' | cut -c1-300; echo; }
  close() { for u in $(systemctl --user list-units --plain --no-legend 'app-*' | awk '{print $1}' | grep -v 'viareto\|plasma'); do systemctl --user stop "$u"; done; sleep 2; }
  terminal() { echo konsole -e $1; }
fi
update-desktop-database "$A"; $CLI default-browser set; echo "default: $(xdg-settings get default-web-browser)"
one() { # ID NAME TITLE FX FY KEY EXTRA COMMAND…
  local id=$1 name=$2 title=$3 fx=$4 fy=$5 key=$6 extra=$7 place; shift 7; desk; echo "  $name, key $key"; case $HALF.$id in plasma.try-evince) id=org.gnome.Evince;; plasma.evince_evince) id=snap-try;; esac; start $id "$name" "$@"
  place=$(at "$title" 0.5 0.5); sleep $extra; place=$(at "$title" $fx $fy); sleep 1; n=$((n + 1)); shot $P/$(printf %02d $n)-$id.png
  [ -z "$place" ] && { echo "    no window"; titles; close; return; }
  [ $fx = 0 ] || press $place $key; new 6 || { titles; [ $fx = 0 ] || press $place $key; new 6; shot $P/$(printf %02d $n)-$id-after.png; }; [ "$keep" = yes ] || close; }
rounds() { echo "== $1"; echo "  a service without a window"; systemd-run --user -q xdg-open https://a.example/service; new 8
  one try-evince Evince page.pdf 0.5 0.6 - 2 evince $F/page.pdf
  if [ $HALF = gnome ]; then one try-terminal Terminal "" 0.2 0.5 ctrl 4 $(terminal $F/lines.sh); one try-terminal Terminal "" 0 0 - 6 $(terminal $F/open.sh)
  else one org.kde.konsole Konsole lines.sh 0.3 0.5 ctrl 2 $(terminal $F/lines.sh); one org.kde.konsole Konsole open.sh 0 0 - 3 $(terminal $F/open.sh); one org.kde.okular Okular page.pdf 0.6 0.6 - 2 okular $F/page.pdf; fi
  one thunderbird Thunderbird Links 0.4 0.7 - 10 /opt/thunderbird/thunderbird $F/mail.eml
  one libreoffice-writer Writer office.html 0.4 0.6 ctrl 8 libreoffice --norestore --writer $F/office.html
  one slack Slack Slack 0.207 0.61 - 8 slack
  one evince_evince 'Snap Evince' snap.pdf 0.5 0.6 - 3 /snap/bin/evince $F/snap.pdf
  one flatpak-try 'Flatpak Evince' flatpak.pdf 0.5 0.6 - 3 flatpak run --file-forwarding org.gnome.Evince @@ $F/flatpak.pdf @@; }
systemd-run --user -q --unit=app-com.stokaro.viareto@1.service -p Type=exec --setenv=VIARETO_DATA_DIR=$VIARETO_DATA_DIR $PWD/target/debug/viareto --resident; sleep 5
rounds "with the application"
if [ $HALF != gnome ]; then echo "== the keys"; for key in shift ctrl alt super; do echo " $key"; one org.kde.konsole Konsole lines.sh 0.3 0.5 "$key" 2 $(terminal $F/lines.sh); one try-evince Evince page.pdf 0.5 0.6 $key 2 evince $F/page.pdf; one org.kde.okular Okular page.pdf 0.6 0.6 $key 2 okular $F/page.pdf; one thunderbird Thunderbird Links 0.4 0.7 $key 10 /opt/thunderbird/thunderbird $F/mail.eml; one slack Slack Slack 0.207 0.61 $key 8 slack; done; fi
systemctl --user stop app-com.stokaro.viareto@1.service; sleep 2; rounds "without it"
echo "== the time"; cargo test -q --release -p viareto-system --test source -- --nocapture 2>&1 | grep -v '^$' | tail -4; ls /usr/share/applications | wc -l
exit 0
