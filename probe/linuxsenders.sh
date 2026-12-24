#!/bin/bash
# Which app a link came from: the caller on the bus, the parents and the systemd scopes, for links from real apps on GNOME.
. /etc/os-release; echo "== $PRETTY_NAME"; mkdir -p pics t/files; W=$PWD; export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -qq; sudo apt-get install -y -qq gnome-shell gnome-terminal evince nautilus libreoffice-writer libreoffice-gtk3 xdg-desktop-portal xdg-desktop-portal-gnome flatpak python3-gi xdotool wget dbus-user-session gnome-session-bin > t/apt.log 2>&1; tail -1 t/apt.log
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0
wget -q -O t/tb.tar.xz 'https://download.mozilla.org/?product=thunderbird-esr-latest-ssl&os=linux64&lang=en-US' && sudo tar -xf t/tb.tar.xz -C /opt && ls /opt/thunderbird/thunderbird
wget -q -O t/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb && sudo apt-get install -y -qq ./t/slack.deb > t/slack.log 2>&1; ls /usr/share/applications/slack.desktop
sudo snap install thunderbird 2>&1 | tail -1; sudo snap install evince 2>&1 | tail -1
sudo flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo; sudo flatpak install -y --noninteractive flathub org.gnome.Evince > t/flatpak.log 2>&1; tail -1 t/flatpak.log
sudo loginctl enable-linger "$USER"; sleep 3; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
systemctl --user is-system-running
A=$HOME/.local/share/applications; mkdir -p "$A" "$HOME/.local/share/dbus-1/services" "$HOME/.config"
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
entry() { printf '[Desktop Entry]\nType=Application\nName=Recorder\nExec=/usr/bin/python3 %s/t/recorder.py --command %%u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nDBusActivatable=%s\n' "$W" "$1" > "$A/com.example.recorder.desktop"; update-desktop-database "$A" 2>/dev/null; }
printf '[D-BUS Service]\nName=com.example.recorder\nExec=/usr/bin/python3 %s/t/recorder.py --service\n' "$W" > "$HOME/.local/share/dbus-1/services/com.example.recorder.service"
printf '[Default Applications]\nx-scheme-handler/http=com.example.recorder.desktop\nx-scheme-handler/https=com.example.recorder.desktop\n' > "$HOME/.config/mimeapps.list"
entry true
# The files
page() { python3 -c 'import sys; print("<html><body>" + "".join("<p><a href=\"%s\" style=\"font-size:40px\">A long line of text that is one link, from the left to the right side of the page</a></p>" % sys.argv[1] for _ in range(20)) + "</body></html>")' "$1"; }
F=$HOME/files; mkdir -p "$F"; page https://a.example/office > "$F/office.html"
python3 - "$F" <<'P'
import sys
for name in "native", "snap", "flatpak":
    objects = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Annots[4 0 R]>>", f"<</Type/Annot/Subtype/Link/Rect[0 0 600 800]/Border[0 0 5]/A<</S/URI/URI(https://a.example/pdf-{name})>>>>"]
    out = "%PDF-1.4\n"; places = []
    for i, o in enumerate(objects): places.append(len(out)); out += f"{i+1} 0 obj{o}endobj\n"
    table = len(out); out += "xref\n0 5\n0000000000 65535 f \n" + "".join(f"{p:010} 00000 n \n" for p in places) + f"trailer<</Size 5/Root 1 0 R>>\nstartxref\n{table}\n%%EOF"
    open(f"{sys.argv[1]}/{name}.pdf", "w").write(out)
P
for n in native snap; do { printf 'From: A <a@a.example>\nTo: B <b@b.example>\nSubject: Links\nDate: Thu, 24 Dec 2026 10:00:00 +0000\nMessage-ID: <1@a.example>\nMIME-Version: 1.0\nContent-Type: text/html; charset=utf-8\n\n'; page "https://a.example/mail-$n"; } > "$F/mail-$n.eml"; done
printf '#!/bin/sh\nclear; for i in $(seq 40); do echo "https://a.example/terminal/a/long/address/that/is/easy/to/hit/with/the/pointer"; done; sleep 600\n' > "$F/lines.sh"
printf '#!/bin/sh\nsleep 2; xdg-open https://a.example/xdg-open-in-terminal; sleep 600\n' > "$F/open.sh"; chmod +x "$F"/*.sh
# The desktop
gsettings set org.gnome.shell welcome-dialog-last-shown-version 99; gsettings set org.gnome.desktop.interface enable-animations false
export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=gnome LIBGL_ALWAYS_SOFTWARE=1
systemctl --user import-environment XDG_CURRENT_DESKTOP XDG_SESSION_TYPE LIBGL_ALWAYS_SOFTWARE
systemd-run --user --unit=desk gnome-shell --headless --virtual-monitor 1400x1000 --unsafe-mode --wayland-display wayland-9 2>&1; sleep 12
export WAYLAND_DISPLAY=wayland-9 DISPLAY=:0; systemctl --user import-environment WAYLAND_DISPLAY DISPLAY; dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP
gn() { python3 probe/gn.py "$@"; }
gn eval 'Main.overview.hide()'; systemctl --user status desk --no-pager 2>&1 | head -5
SEEN=0; touch t/got.txt
new() { sleep "${1:-4}"; tail -n +$((SEEN + 1)) t/got.txt; local n; n=$(wc -l < t/got.txt); [ "$n" = "$SEEN" ] && echo "    got nothing"; SEEN=$n; }
# override ID "command": the entry of an app that opens our file, so that the shell starts it like a click on its icon
override() { local from=$1 id=$2 command=$3; { sed -E "s|^Exec=.*|Exec=$command|; /^DBusActivatable/d; /^Actions/d; /^\[Desktop Action/,\$d" "$from"; echo; } > "$A/$id"; }
launch() { gn eval "imports.gi.Shell.AppSystem.get_default().lookup_app('$1').launch(0, -1, 0)" ; }
all() {
  echo "== $1: commands"; echo "  xdg-open"; xdg-open https://a.example/xdg-open; new; echo "  gio open"; gio open https://a.example/gio; new
  echo "  a service without a window"; systemd-run --user -q xdg-open https://a.example/service; new
  echo "== $1: apps"
  for app in "org.gnome.Evince.desktop 0.5 0.6 -" "org.gnome.Terminal.desktop 0.2 0.5 ctrl" "open-in-terminal.desktop - - -" "thunderbird-native.desktop 0.4 0.7 -" "libreoffice-writer.desktop 0.4 0.6 ctrl" "evince_evince.desktop 0.5 0.6 -" "thunderbird_thunderbird.desktop 0.4 0.7 -" "flatpak-evince.desktop 0.5 0.6 -" "slack.desktop 0.5 0.6 -"; do
    set -- $app; echo "  $1"; launch "$1"; case $1 in thunderbird*|slack*|libre*) sleep 22;; *) sleep 7;; esac
    gn eval 'JSON.stringify(global.get_window_actors().map(a => a.meta_window).map(w => [w.get_title(), w.get_wm_class(), w.get_pid(), w.has_focus()]))' | cut -c1-600
    n=$((n + 1)); gn shot "$W/pics/$(printf %02d $n)-${1%.desktop}.png"
    if [ "$2" != - ]; then
      at=$(gn eval "(() => { const w = global.display.focus_window; if (!w) return 'none'; const r = w.get_frame_rect(); return Math.round(r.x + r.width * $2) + ' ' + Math.round(r.y + r.height * $3); })()" | grep -o '[0-9]\+ [0-9]\+' | head -1); echo "    click at $at with $4"
      python3 probe/gnclick.py $at "$4"; fi
    new; gn eval 'global.get_window_actors().map(a => a.meta_window).forEach(w => w.delete(global.get_current_time()))' > /dev/null; sleep 3
  done
}
override /usr/share/applications/org.gnome.Evince.desktop org.gnome.Evince.desktop "evince $F/native.pdf"
override /usr/share/applications/org.gnome.Terminal.desktop org.gnome.Terminal.desktop "gnome-terminal -- $F/lines.sh"
override /usr/share/applications/org.gnome.Terminal.desktop open-in-terminal.desktop "gnome-terminal -- $F/open.sh"
printf '[Desktop Entry]\nType=Application\nName=Thunderbird\nExec=/opt/thunderbird/thunderbird %s/mail-native.eml\n' "$F" > "$A/thunderbird-native.desktop"
override /usr/share/applications/libreoffice-writer.desktop libreoffice-writer.desktop "libreoffice --norestore --writer $F/office.html"
override /var/lib/snapd/desktop/applications/evince_evince.desktop evince_evince.desktop "/snap/bin/evince $F/snap.pdf"
override /var/lib/snapd/desktop/applications/thunderbird_thunderbird.desktop thunderbird_thunderbird.desktop "/snap/bin/thunderbird $F/mail-snap.eml"
printf '[Desktop Entry]\nType=Application\nName=Flatpak Evince\nExec=flatpak run --file-forwarding org.gnome.Evince @@ %s/flatpak.pdf @@\n' "$F" > "$A/flatpak-evince.desktop"
update-desktop-database "$A"; sleep 4
all "over the bus"
pkill -f 'recorder.py --service'; entry false; sleep 4
all "with a command"
journalctl --user -u desk --no-pager 2>/dev/null | tail -5 | cut -c1-200
exit 0
