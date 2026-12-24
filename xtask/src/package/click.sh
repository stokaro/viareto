#!/bin/sh
# Becomes the default browser as a user, and opens links the way a desktop does.
#
# usage: click.sh package
#        click.sh archive FOLDER
set -u
log=/tmp/fake-browser.log
id=com.stokaro.viareto
data=$HOME/.local/share

if [ "${IN_SESSION:-}" = "" ]; then
    # A desktop tells the bus where the display is, so the bus is inside.
    XDG_RUNTIME_DIR=$HOME/run
    mkdir -m 700 "$XDG_RUNTIME_DIR"
    export XDG_RUNTIME_DIR
    exec env IN_SESSION=1 xvfb-run -a dbus-run-session -- sh "$0" "$@"
fi
kind=$1
cli=viareto-cli
[ "$kind" = package ] || cli=$2/viareto-cli

say() {
    if [ "$1" = 0 ]; then echo "ok $2"; else
        echo "FAILED $2"
        printf '%s\n' "$3" | tail -n 40 | sed 's/^/    /'
    fi
}
arrived() {
    for _ in $(seq 100); do
        grep -qxF "$1" "$log" 2>/dev/null && return 0
        sleep 0.2
    done
    return 1
}

output=$("$cli" primary set --app fake-browser 2>&1 && "$cli" default-browser set 2>&1)
say $? "it becomes the default browser" "$output"
default=$(xdg-settings get default-web-browser 2>&1)
[ "$default" = "$id.desktop" ]
say $? "the desktop names it" "$default"
own=$(find "$data" -name "*$id*" 2>/dev/null)
if [ "$kind" = package ]; then
    [ -z "$own" ]
    say $? "the files of the package are enough" "$own"
else
    [ "$(printf '%s\n' "$own" | wc -l)" = 4 ]
    say $? "it writes the files for the desktop" "$own"
fi

# Without a pipe, because a program that is started would keep it open.
gio open https://a.example/first >/tmp/said 2>&1
arrived https://a.example/first
say $? "a link opens" "$(cat /tmp/said) $(cat "$log" 2>&1) $(pgrep -a viareto)"
output=$(pgrep -a viareto)
[ "$(printf '%s\n' "$output" | grep -c -- --dbus-service)" = 1 ]
say $? "the bus has started it" "$output"
gio open https://a.example/second >/tmp/said 2>&1
arrived https://a.example/second
say $? "the next link goes to the same program" "$(cat /tmp/said) $(cat "$log")"
xdg-open https://a.example/third >/tmp/said 2>&1
arrived https://a.example/third
say $? "a link of xdg-open opens" "$(cat /tmp/said) $(cat "$log")"
[ "$(sort "$log" | uniq -d | wc -l)" = 0 ] && [ "$(pgrep -c viareto)" = 1 ]
say $? "no link opens twice" "$(cat "$log") $(pgrep -a viareto)"
pkill -x viareto
sleep 1

if [ "$kind" = archive ]; then
    output=$("$cli" default-browser remove 2>&1) && own=$(find "$data" -name "*viareto*" -not -type d)
    [ -z "$own" ]
    say $? "it takes its files away" "$output $own"
fi
