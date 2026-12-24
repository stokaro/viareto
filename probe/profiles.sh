#!/bin/bash
# Profiles of browsers from Flatpak and Snap, on a disposable Linux of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics t; . /etc/os-release; echo "== $PRETTY_NAME"
sudo apt-get update -q > t/apt.log 2>&1; sudo apt-get install --yes --no-install-recommends flatpak dbus-user-session xvfb openbox xdotool imagemagick sqlite3 libgtk-4-dev libadwaita-1-dev >> t/apt.log 2>&1 || tail -5 t/apt.log
sudo loginctl enable-linger $USER; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus; sleep 2; systemctl --user is-system-running
cargo build -q -p viareto-cli || exit 1; V=$PWD/target/debug/viareto-cli
sudo sysctl -q kernel.apparmor_restrict_unprivileged_userns=0
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y --noninteractive flathub org.mozilla.firefox org.chromium.Chromium > t/flatpak.log 2>&1 || tail -5 t/flatpak.log; flatpak list --user --app --columns=application,version
sudo snap install chromium > t/snap.log 2>&1 || tail -3 t/snap.log; sudo snap install firefox >> t/snap.log 2>&1 || tail -3 t/snap.log; snap list | grep -E 'firefox|chromium'
export XDG_DATA_DIRS="$HOME/.local/share/flatpak/exports/share:/usr/local/share:/usr/share:/var/lib/snapd/desktop" DISPLAY=:77 VIARETO_DATA_DIR=$PWD/t/data
Xvfb :77 -screen 0 1280x900x24 -noreset > t/xvfb.log 2>&1 & sleep 1; openbox > /dev/null 2>&1 &
dbus-update-activation-environment --systemd DISPLAY XDG_DATA_DIRS 2>/dev/null
mkdir -p t/www; for n in a b c d e; do echo "<title>$n</title>$n" > t/www/$n.html; done; (cd t/www; python3 -m http.server 8123 > ../www.log 2>&1 &)
end() { pkill -f 'chrom' ; pkill -f firefox; sleep 4; pkill -9 -f 'chrom'; pkill -9 -f firefox; sleep 1; }
visited() { # PAGE: which profile has it
  find "$ROOT" \( -name History -o -name places.sqlite \) 2>/dev/null | while read -r f; do mkdir -p t/db; rm -f t/db/*; cp "$f" t/db/x; cp "$f-wal" t/db/x-wal 2>/dev/null; cp "$f-journal" t/db/x-journal 2>/dev/null; T=urls; [ "$(basename "$f")" = places.sqlite ] && T=moz_places; [ "$(sqlite3 t/db/x "select count(*) from $T where url like '%/$1.html'" 2>/dev/null)" -gt 0 ] 2>/dev/null && echo "    /$1.html is in $(basename "$(dirname "$f")")"; done | grep . || echo "    /$1.html is nowhere"; }
shot() { import -window root pics/$1.png; }
list() { $V browsers --json | python3 -c '
import json,sys
d=json.load(sys.stdin)
for b in d.get("browsers", d if isinstance(d, list) else []):
    if b.get("id")==sys.argv[1]: print(json.dumps(b, indent=1)[:1800])' "$1"; }
$V browsers
chromium_like() { # NAME ID ROOT COMMAND...
  NAME=$1 ID=$2 ROOT=$3; shift 3; echo; echo "=== $NAME"
  ("$@" --no-first-run --no-default-browser-check --profile-directory=Default about:blank > t/$NAME.log 2>&1 &); sleep 12; ("$@" --no-first-run --profile-directory="Profile 1" about:blank >> t/$NAME.log 2>&1 &); sleep 8; shot $NAME-1; end
  L=$(find "$ROOT" -name 'Local State' 2>/dev/null | head -1); echo "  $L"
  python3 - "$L" <<'P'
import json,sys
p=sys.argv[1]; d=json.load(open(p)); c=d["profile"]["info_cache"]; print("  profiles:", {k:v.get("name") for k,v in c.items()})
c["Profile 1"]["name"]="Work"; c["Profile 1"]["is_using_default_name"]=False; json.dump(d,open(p,"w"))
P
  list $ID; steps; }
steps() {
  echo "  closed, the profile Work"; $V open --app "$ID" --profile Work http://localhost:8123/a.html; sleep 14; shot $NAME-2; visited a
  echo "  running, the first profile"; $V open --app "$ID" --profile "$FIRST" http://localhost:8123/b.html; sleep 14; visited b
  echo "  both running, Work"; $V open --app "$ID" --profile Work http://localhost:8123/c.html; sleep 14; visited c; shot $NAME-3
  echo "  a private window"; $V open --app "$ID" --private http://localhost:8123/d.html; sleep 8; visited d; grep -c '/d.html' t/www.log; end; }
firefox_like() { NAME=$1 ID=$2 ROOT=$3; shift 3; echo; echo "=== $NAME"
  ("$@" about:blank > t/$NAME.log 2>&1 &); sleep 15; shot $NAME-1; end; timeout 20 "$@" -CreateProfile Work 2>&1 | tail -1; find "$ROOT" -name profiles.ini | while read -r f; do echo "  $f"; sed 's/^/    /' "$f"; done
  FIRST=default-release; list $ID; steps; }
FIRST="Your Chromium"
chromium_like flatpak-chromium org.chromium.Chromium ~/.var/app/org.chromium.Chromium flatpak run --user org.chromium.Chromium
chromium_like snap-chromium chromium_chromium ~/snap/chromium /snap/bin/chromium
firefox_like flatpak-firefox org.mozilla.firefox ~/.var/app/org.mozilla.firefox flatpak run --user org.mozilla.firefox
firefox_like snap-firefox firefox_firefox ~/snap/firefox /snap/bin/firefox
kill $(jobs -p) 2>/dev/null; exit 0
