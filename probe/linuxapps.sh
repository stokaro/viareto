#!/bin/bash
# Links of services in their real apps on Ubuntu.
mkdir -p pics got; . /etc/os-release; echo "$PRETTY_NAME $(uname -m)"
sudo apt-get update -qq >/dev/null 2>&1; sudo apt-get install -y -qq xvfb openbox xdotool imagemagick dbus-x11 > got/apt.txt 2>&1 || tail -3 got/apt.txt
curl -fsSL -o got/zoom.deb https://zoom.us/client/latest/zoom_amd64.deb; curl -fsSL -o got/discord.deb "https://discord.com/api/download?platform=linux&format=deb"
curl -fsSL -o got/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb || echo "no deb of Slack"
curl -fsSL -o got/tg.tar.xz https://telegram.org/dl/desktop/linux && tar -C got -xf got/tg.tar.xz && ls got/Telegram
for d in zoom discord slack; do sudo apt-get install -y -qq ./got/$d.deb > got/$d.txt 2>&1 && dpkg-deb -f got/$d.deb Package Version | tr '\n' ' ' && echo || tail -3 got/$d.txt; done
cargo build -q -p viareto-cli 2>&1 | tail -5; CLI=$PWD/target/debug/viareto-cli
export XDG_DATA_DIRS=/usr/local/share:/usr/share:/var/lib/snapd/desktop VIARETO_DATA_DIR=$PWD/demo; mkdir -p demo
echo '{"schema_version":1,"links":{"expand":false}}' > demo/settings.json
grep -l 'x-scheme-handler' /usr/share/applications/*.desktop 2>/dev/null
cat > got/inside.sh <<'IN'
openbox >/dev/null 2>&1 & sleep 1
(cd got/Telegram && ./Telegram >/dev/null 2>&1 &) ; sleep 12; pkill -x Telegram; sleep 2; grep -l 'scheme-handler/tg' ~/.local/share/applications/*.desktop
run() { name=$1; link=$2; echo "-- $name"; $CLI route "$link"; $CLI open "$link" 2>&1 | cut -c1-300; sleep 25
  ps -eo args | grep -E "$3" | grep -v 'grep\|type=\|viareto' | cut -c1-240 | sort -u | head -4 | sed 's/^/    runs: /'
  for w in $(xdotool search --onlyvisible --name . 2>/dev/null); do echo "    window: $(xdotool getwindowname $w)"; done | sort -u | head -8
  import -window root pics/$name.png; pkill -f "$4"; sleep 3; }
run zoom 'https://zoom.us/j/12345?pwd=abc' 'zoommtg|zoomus' /opt/zoom
run slack 'https://app.slack.com/client/T00000000/C00000000' 'slack:' /usr/lib/slack
run discord 'https://discord.com/invite/discord-testers' 'discord:|Discord' Discord
run telegram 'https://t.me/telegram' 'tg:' Telegram/Telegram
IN
export CLI; perl -e 'alarm shift; exec @ARGV' 400 xvfb-run -a -s "-screen 0 1400x900x24" dbus-run-session bash got/inside.sh 2>&1 | grep -v 'dbus-daemon\|GLib\|WARNING'
exit 0
