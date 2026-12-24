#!/bin/bash
# Which app a link came from on Plasma with systemd, under X11: KDE's libraries start the browser as a service of its own.
. /etc/os-release; echo "== $PRETTY_NAME"; mkdir -p pics t/files; W=$PWD/t; F=$W/files; P=$PWD/pics; export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -qq; sudo apt-get install -y -qq --no-install-recommends kwin-x11 plasma-workspace kde-cli-tools konsole okular dolphin evince libreoffice-writer libreoffice-kf5 xvfb xdotool x11-utils imagemagick python3-gi wget dbus-user-session qdbus-qt5 xterm openbox > t/apt.log 2>&1; tail -1 t/apt.log
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0
wget -q -O t/tb.tar.xz 'https://download.mozilla.org/?product=thunderbird-esr-latest-ssl&os=linux64&lang=en-US' && sudo tar -xf t/tb.tar.xz -C /opt && ls /opt/thunderbird/thunderbird
wget -q -O t/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb && sudo apt-get install -y -qq ./t/slack.deb > t/slack.log 2>&1; ls /usr/share/applications/slack.desktop
sudo loginctl enable-linger "$USER"; sleep 3; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
export DISPLAY=:77 XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=5 XDG_SESSION_TYPE=x11 XDG_MENU_PREFIX=plasma- KDE_APPLICATIONS_AS_SERVICE=1 LIBGL_ALWAYS_SOFTWARE=1 QT_QPA_PLATFORM=xcb
Xvfb :77 -screen 0 1400x1000x24 >/dev/null 2>&1 & sleep 2
systemctl --user import-environment DISPLAY XDG_CURRENT_DESKTOP KDE_FULL_SESSION KDE_SESSION_VERSION XDG_SESSION_TYPE XDG_MENU_PREFIX KDE_APPLICATIONS_AS_SERVICE; dbus-update-activation-environment --all
kwin_x11 >t/kwin.log 2>&1 & sleep 4; plasmashell >t/shell.log 2>&1 & kded5 >/dev/null 2>&1 & sleep 8
cat > t/recorder.py <<'P'
import os, subprocess, sys, time
GOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "got.txt")
def read(path):
    try: return open(path).read()
    except OSError as e: return ""
def one(pid):
    try: exe = os.readlink(f"/proc/{pid}/exe")
    except OSError: exe = "?"
    group = read(f"/proc/{pid}/cgroup").strip().split("/")[-1]
    args = read(f"/proc/{pid}/cmdline").replace("\0", " ").strip()[:70]
    return f"{pid} {exe} «{args}» in {group}"
def chain(pid):
    out = []
    while pid > 1 and len(out) < 8:
        out.append(one(pid)); stat = read(f"/proc/{pid}/stat")
        if not stat: break
        pid = int(stat.rsplit(")", 1)[1].split()[1])
    return out
def note(how, link, pid, more):
    with open(GOT, "a") as f:
        f.write(f"    link: {link} by {how}\n" + "".join(f"      {n}: {line}\n" for n, line in enumerate(chain(pid))) + f"      {more}\n")
if sys.argv[1] == "--command":
    env = {k: v for k, v in os.environ.items() if k in ("XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID", "GIO_LAUNCHED_DESKTOP_FILE", "SNAP", "FLATPAK_ID")}
    note("a command", " ".join(sys.argv[2:]), os.getppid(), f"own group {read('/proc/self/cgroup').strip().split('/')[-1]}; {env}")
else:
    import gi; from gi.repository import Gio, GLib
    xml = "<node><interface name='org.freedesktop.Application'><method name='Activate'><arg type='a{sv}' direction='in'/></method><method name='Open'><arg type='as' direction='in'/><arg type='a{sv}' direction='in'/></method></interface></node>"
    def call(bus, sender, path, iface, method, args, inv):
        pid = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetConnectionUnixProcessID", GLib.Variant("(s)", (sender,)), None, 0, 1000, None).unpack()[0]
        got = args.unpack(); note("the bus", " ".join(got[0]) if method == "Open" else method, pid, f"data {got[-1]}"); inv.return_value(None)
    bus = Gio.bus_get_sync(Gio.BusType.SESSION); node = Gio.DBusNodeInfo.new_for_xml(xml)
    bus.register_object("/com/example/recorder", node.interfaces[0], call, None, None)
    Gio.bus_own_name_on_connection(bus, "com.example.recorder", 0, None, None); GLib.MainLoop().run()
P
sed -i 's|if sys.argv\[1\] == "--command":|import re\ndef front():\n    out = subprocess.run("xprop -root _NET_ACTIVE_WINDOW", shell=True, capture_output=True, text=True).stdout; w = re.search("0x[0-9a-f]+", out)\n    return " ".join(subprocess.run(["xprop", "-id", w[0], "WM_CLASS", "_NET_WM_PID", "_GTK_APPLICATION_ID"], capture_output=True, text=True).stdout.split()) if w else out\nif sys.argv[1] == "--command":|; s|{env}")|{env}; window: {front()}")|; s|f"data {got\[-1\]}"|f"data {got[-1]}; window: {front()}"|' t/recorder.py; python3 -m py_compile t/recorder.py && echo recorder ok
A=$HOME/.local/share/applications; mkdir -p "$A" "$HOME/.local/share/dbus-1/services" "$HOME/.config"
entry() { printf '[Desktop Entry]\nType=Application\nName=Recorder\nExec=/usr/bin/python3 %s/recorder.py --command %%u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nDBusActivatable=%s\n' "$W" "$1" > "$A/com.example.recorder.desktop"; update-desktop-database "$A"; kbuildsycoca5 > /dev/null 2>&1; xdg-settings set default-web-browser com.example.recorder.desktop; echo "default: $(xdg-settings get default-web-browser)"; }
printf '[D-BUS Service]\nName=com.example.recorder\nExec=/usr/bin/python3 %s/recorder.py --service\n' "$W" > "$HOME/.local/share/dbus-1/services/com.example.recorder.service"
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

sed 's|<a@a|<c@a|' $F/mail.eml > /dev/null
SEEN=0; n=0; touch $W/got.txt
new() { sleep ${1:-4}; tail -n +$((SEEN + 1)) $W/got.txt; local l; l=$(wc -l < $W/got.txt); [ $l = $SEEN ] && echo "    got nothing"; SEEN=$l; }
one() { # NAME TITLE WAIT FX FY KEY COMMAND…: starts the app as Plasma's menu does, in a unit of its own
  local name=$1 title=$2 wait=$3 fx=$4 fy=$5 key=$6; shift 6; echo "  $name, key $key"; systemd-run --user -q --unit="app-$name-$RANDOM" --setenv=DISPLAY=:77 "$@"; sleep $wait
  local w; w=$(xdotool search --onlyvisible --name "$title" 2>/dev/null | tail -1); [ -z "$w" ] && echo "    no window '$title'"; xdotool windowactivate --sync $w 2>/dev/null; sleep 1
  n=$((n + 1)); import -window root $P/$(printf %02d $n)-$name.png
  if [ $fx != - ] && [ -n "$w" ]; then eval "$(xdotool getwindowgeometry --shell $w)"; [ $key = - ] || xdotool keydown $key; xdotool mousemove $(python3 -c "print(int($X + $WIDTH * $fx) - 3, int($Y + $HEIGHT * $fy))"); sleep 0.4; xdotool mousemove_relative 3 0; sleep 0.4; xdotool click 1; sleep 1; [ $key = - ] || xdotool keyup $key; fi
  new 6; [ "$keep" = yes ] || { [ -n "$w" ] && xdotool windowclose $w; systemctl --user stop "app-$name-*" 2>/dev/null; sleep 2; }
}
for way in true false; do echo "== DBusActivatable=$way"; entry $way; sleep 2
  echo "  xdg-open"; timeout 20 xdg-open https://a.example/xdg-open; new 5; echo "  a service without a window"; systemd-run --user -q xdg-open https://a.example/service; new 6
  one okular page.pdf 7 0.6 0.6 - okular $F/page.pdf
  one konsole Konsole 6 0.3 0.5 ctrl konsole -e $F/lines.sh
  one in-konsole Konsole 7 - - - konsole -e $F/open.sh
  one evince page.pdf 6 0.5 0.6 - evince $F/page.pdf
  one thunderbird Links 18 0.4 0.7 - /opt/thunderbird/thunderbird $F/mail.eml
  one libreoffice office.html 20 0.4 0.6 ctrl libreoffice --norestore --writer $F/office.html
  one slack Slack 25 0.25 0.61 - slack
done
echo "== the keys"; keep=yes
for key in shift ctrl alt super; do echo "  $key"; one okular page.pdf 6 0.6 0.6 $key okular $F/page.pdf; one evince page.pdf 6 0.5 0.6 $key evince $F/page.pdf; one thunderbird Links 14 0.4 0.7 $key /opt/thunderbird/thunderbird $F/mail.eml; pkill thunderbird; one slack Slack 16 0.25 0.61 $key slack; pkill -x slack; pkill okular; pkill evince; sleep 2; done
exit 0
