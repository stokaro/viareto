#!/bin/sh
# Becomes the default browser as a user, and opens links the way a desktop does.
#
# usage: click.sh SESSION package
#        click.sh SESSION archive FOLDER
#
# SESSION is x11, gnome or plasma. session.sh starts it.
set -u
here=$(dirname "$0")
if [ "${IN_SESSION:-}" = "" ]; then
    exec sh "$here/session.sh" "$1" sh "$0" "$@"
fi
log=/tmp/links.log
id=com.stokaro.viareto
data=$HOME/.local/share
kind=$2
bin=/usr/bin
[ "$kind" = package ] || bin=$3
cli=$bin/viareto-cli

say() {
    if [ "$1" = 0 ]; then echo "ok $2"; else
        echo "FAILED $2"
        printf '%s\n' "$3" | tail -n 40 | sed 's/^/    /'
        # The first failure is the one to look at.
        [ -e "$KEEP/screen.png" ] || [ -e "$KEEP/screen.xwd" ] || sh "$here/session.sh" picture "$KEEP/screen"
    fi
}
# arrived BROWSER LINK
arrived() {
    for _ in $(seq 100); do
        grep -qxF "$1 $2" "$log" 2>/dev/null && return 0
        sleep 0.2
    done
    return 1
}
# A desktop that does not answer must not stop the check.
open_link() { timeout 40 xdg-open "$1"; }
about() { echo "$(cat /tmp/said) $(cat "$log" 2>&1) $(pgrep -a viareto)"; }

if [ "$EXPECT_SHELL" = plasma ]; then
    output=$(timeout 15 "$bin/viareto" --check-plasma-display 2>&1)
    say $? "the Plasma display and QML are available" "$output"
fi
mkdir -p "$HOME/.config/viareto" "$KEEP"
sed 's/@SECOND@/second-browser/; s/@GONE@/gone-browser/' "$here/settings.json" >"$HOME/.config/viareto/settings.json"
for scheme in http https; do
    gio mime "x-scheme-handler/$scheme" second-browser.desktop >/dev/null
done
output=$("$cli" primary set --app first-browser 2>&1 && "$cli" default-browser set 2>&1)
say $? "it becomes the default browser" "$output"
default=$(xdg-settings get default-web-browser 2>&1)
[ "$default" = "$id.desktop" ]
say $? "the desktop names it" "$default"
own=$(find "$data" -name "*$id*" 2>/dev/null)
if [ "$kind" = package ]; then
    [ -z "$own" ]
    say $? "the files of the package are enough" "$own"
else
    [ "$(printf '%s\n' "$own" | wc -l)" = 5 ]
    say $? "it writes the files for the desktop" "$own"
fi

# Without a pipe, because a program that is started would keep it open.
gio open https://a.example/first >/tmp/said 2>&1
arrived first https://a.example/first
say $? "a link opens in the primary browser" "$(about)"
output=$(pgrep -a viareto)
[ "$(printf '%s\n' "$output" | grep -c -- --dbus-service)" = 1 ]
say $? "the bus has started it" "$output"
pid=$(pgrep viareto)
program=$(readlink "/proc/$pid/exe")
if [ "$program" = "$bin/viareto-$EXPECT_SHELL" ]; then
    say 0 "the desktop started $EXPECT_SHELL" ""
else
    say 1 "the desktop started $EXPECT_SHELL" "$program $output"
fi
gio open https://a.example/second >/tmp/said 2>&1
arrived first https://a.example/second
say $? "the next link goes to the same program" "$(about)"
open_link https://a.example/third >/tmp/said 2>&1
arrived first https://a.example/third
say $? "a link of xdg-open opens" "$(about)"
open_link https://wiki.second.example/ >/tmp/said 2>&1
arrived second https://wiki.second.example/
say $? "a rule opens a link in the second browser" "$(about)"
open_link https://a.example/one >/tmp/said 2>&1 &
open_link https://second.example/two >>/tmp/said 2>&1 &
arrived first https://a.example/one && arrived second https://second.example/two
say $? "two links at once open" "$(about)"
open_link https://gone.example/ >/tmp/said 2>&1
arrived first https://gone.example/
say $? "without its browser, a link opens in the primary one" "$(about)"
sleep 1
[ "$(wc -l <"$log")" = 7 ] && [ "$(pgrep -c viareto)" = 1 ]
say $? "one application, and no link twice" "$(about)"
if [ "$program" = "$bin/viareto-$EXPECT_SHELL" ]; then
    kill -TERM "$pid"
fi
sleep 1

# In the session without a desktop, verify.sh removes the package and nothing
# else.
if [ "$kind" != package ] || [ "$1" != x11 ]; then
    output=$("$cli" default-browser remove 2>&1) && own=$(find "$data" -name "*viareto*" -not -type d)
    [ -z "$own" ]
    say $? "it takes its files away" "$output $own"
    default=$(xdg-settings get default-web-browser 2>&1)
    [ "$default" = second-browser.desktop ]
    say $? "the desktop names the browser from before" "$default $output"
    open_link https://a.example/after >/tmp/said 2>&1
    arrived second https://a.example/after
    say $? "a link opens in the browser from before" "$(about)"
fi
cp -R "$log" "$HOME/.local/state/viareto" "$HOME/.config/viareto" "$KEEP" 2>/dev/null
exit 0
