#!/bin/sh
# Run only from exchange.sh in a disposable Debian container on a private X server.
set -eu
[ "${VIARETO_DISPOSABLE:-}" = 1 ] && [ "$(id -u)" != 0 ] && [ -e /.dockerenv ] || exit 2
for link in /sys/class/net/*; do [ "$link" = /sys/class/net/lo ] || exit 2; done
[ "$HOME" = "$PWD/home" ] && [ -f before.json ] && [ -f after.json ] || exit 2
case "$1" in
    gtk) export XDG_CURRENT_DESKTOP=GNOME ;;
    plasma) export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 ;;
    *) exit 2 ;;
esac
export LANG=C.UTF-8 GDK_BACKEND=x11 GTK_A11Y=none GSK_RENDERER=cairo
export QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software GSETTINGS_BACKEND=memory
unset VIARETO_DATA_DIR VIARETO_SHELL

# There is one browser. It records only the URLs of this test.
mkdir -p "$HOME/.local/state/viareto"
echo '{"welcomed":true}' >"$HOME/.local/state/viareto/memory.json"
cat >sink <<'SINK'
#!/bin/sh
printf '%s\n' "$@" >> "$HOME/received"
SINK
chmod 700 sink
cat >"$HOME/.local/share/applications/stand-in.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=Test Browser
Exec=$PWD/sink %u
MimeType=x-scheme-handler/http;x-scheme-handler/https;
Categories=Network;WebBrowser;
DESK
touch "$HOME/received"

active="$PWD/permanent folder"
queued="$PWD/stage"
lock="$XDG_RUNTIME_DIR/viareto/links.lock"
socket="$XDG_RUNTIME_DIR/viareto/links.sock"
openbox >window-manager.log 2>&1 &
wm=$!
resident=''
finish() {
    if [ -n "$resident" ]; then kill -TERM "$resident" 2>/dev/null || :; fi
    kill -TERM "$wm" 2>/dev/null || :
}
trap finish EXIT

# Check only files that should survive a visit to the picker.
sha256sum "$HOME/.local/share/applications/com.stokaro.viareto.desktop" \
    "$HOME/.config/autostart/com.stokaro.viareto.desktop" \
    "$HOME/.config/viareto/settings.json" "$HOME/.config/mimeapps.list" > fixed
check_state() {
    sha256sum --quiet -c fixed
    "$active/viareto-cli" default-browser --json | grep -F '"is_viareto": true'
    cmp expected "$HOME/received"
}
check_programs() {
    cmp "$1.json" "$active/BUILD-INFO.json"
    cmp "$2.json" "$queued/BUILD-INFO.json"
    (cd "$active" && sha256sum --quiet -c "../$1.sha256")
    (cd "$queued" && sha256sum --quiet -c "../$2.sha256")
}
start() {
    printf '%s\n' "$2" >> expected
    "$active/viareto" "$2" &
    resident=$!
    xdotool search --sync --onlyvisible --name '^Choose a browser' >/dev/null
    test "$active/viareto-$1" -ef "/proc/$resident/exe"
    test -S "$socket"
    test -f "$lock"
    # The resident has the lock. A busy result must leave both builds alone.
    if flock -n -E 42 "$lock" mv --exchange --no-copy -T "$queued" "$active"; then
        exit 1
    else
        test "$?" -eq 42
    fi
    check_programs "$3" "$4"
}
select_and_quit() {
    # The window follows the pointer. Aim at the single browser inside it.
    sleep 1
    window=$(xdotool search --onlyvisible --name '^Choose a browser' | head -1)
    width=$(xdotool getwindowgeometry --shell "$window" | sed -n 's/^WIDTH=//p')
    xdotool mousemove --window "$window" "$((width / 2))" 66
    xdotool click 1
    for _ in $(seq 1 50); do
        if cmp -s expected "$HOME/received"; then break; fi
        sleep 0.1
    done
    cmp expected "$HOME/received"
    sleep 0.3
    kill -TERM "$resident"
    wait "$resident"
    resident=''
    test ! -S "$socket"
    check_state
}
swap() {
    mkdir -p "$XDG_RUNTIME_DIR/viareto"
    flock -n -E 42 "$lock" mv --exchange --no-copy -T "$queued" "$active"
    check_programs "$1" "$2"
    check_state
}

start "$1" 'https://one.example/unit?test=1#last' before after
printf '%s\n' 'https://two.example/test' >>expected
"$active/viareto" 'https://two.example/test'
test ! -s "$HOME/received"
select_and_quit
swap after before
start "$1" 'https://three.example/check?route=4#end' after before
select_and_quit
swap before after
start "$1" 'https://four.example/check?route=4#end' before after
select_and_quit
echo "$(uname -m) $1 kept both links and handled the upgrade and rollback"
