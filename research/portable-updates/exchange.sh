#!/bin/sh
# Only run in an empty disposable Linux container as described in README.md.
# Use the archives that both offline clients accepted. This runs the actual CLI.
set -eu
[ "${VIARETO_DISPOSABLE:-}" = 1 ] && [ "$(id -u)" != 0 ] || exit 2
unset VIARETO_DATA_DIR VIARETO_SHELL
input=$PWD
cpu=$(uname -m)
area=$(mktemp -d)
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS
mv --version | head -1
for shell in gtk plasma; do
    mkdir "$area/$shell"
    cd "$area/$shell"
    export HOME="$PWD/home"
    active="$PWD/permanent folder"
    queued="$PWD/stage"
    mkdir -p "$HOME/.config/autostart" "$active" "$queued"
    tar -xf "$input/before/$cpu/$shell.tar.gz" --strip-components=1 -C "$active"
    tar -xf "$input/after/$cpu/$shell.tar.gz" --strip-components=1 -C "$queued"
    cp "$active/BUILD-INFO.json" before.json
    cp "$queued/BUILD-INFO.json" after.json
    if cmp -s before.json after.json; then echo "Use different builds" >&2; exit 1; fi
    # Keep both manifests outside the directories being exchanged.
    (cd "$active" && sha256sum viareto viareto-cli "viareto-$shell") >before.sha256
    (cd "$queued" && sha256sum viareto viareto-cli "viareto-$shell") >after.sha256
    if cmp -s before.sha256 after.sha256; then echo "Use different programs" >&2; exit 1; fi
    cli="$active/viareto-cli"
    if [ "${VIARETO_PICKER:-}" = 1 ]; then
        mkdir -p "$HOME/.config/viareto"
        echo '{"schema_version":1,"links":{"expand":false},"primary":{"type":"prompt"}}' >"$HOME/.config/viareto/settings.json"
    fi
    "$cli" alternative set --prompt
    "$cli" default-browser set
    # This one is a fixture. Keep it even if the update fails.
    printf '[Desktop Entry]\nType=Application\nName=Viareto\nExec="%s/viareto" --resident\n' \
        "$active" > "$HOME/.config/autostart/com.stokaro.viareto.desktop"
    test -f "$HOME/.config/viareto/settings.json"
    app="$HOME/.local/share/applications/com.stokaro.viareto.desktop"
    grep -F "$active/viareto" "$app"
    (cd "$HOME" && find . -type f -print0 | sort -z | xargs -0 sha256sum) >state
    check() {
        cmp "$1.json" "$active/BUILD-INFO.json"
        cmp "$2.json" "$queued/BUILD-INFO.json"
        (cd "$active" && sha256sum --quiet -c "../$1.sha256")
        (cd "$queued" && sha256sum --quiet -c "../$2.sha256")
        test -x "$active/viareto-$shell"
        test "$(find "$active" -name 'viareto-*' -type f | wc -l)" = 2
        "$cli" --version
        "$cli" default-browser --json | grep -F '"is_viareto": true'
        (cd "$HOME" && sha256sum -c --quiet - < ../state)
    }
    check before after
    # Another filesystem must fail without reaching the old installation.
    different=$(mktemp -d /dev/shm/test.XXXXXXXX)
    if mv --exchange --no-copy -T "$different" "$active"; then exit 9; fi
    check before after
    mv --exchange --no-copy -T "$queued" "$active"
    check after before
    mv --exchange --no-copy -T "$queued" "$active"
    check before after
    echo "$cpu $shell passed the failed exchange, upgrade and rollback"
    if [ "${VIARETO_PICKER:-}" = 1 ]; then
        export XDG_RUNTIME_DIR="$PWD/runtime"
        mkdir -m 700 "$XDG_RUNTIME_DIR"
        timeout 60 dbus-run-session -- xvfb-run -a -s '-screen 0 1060x720x24 -nolisten tcp' \
            sh "$input/picker.sh" "$shell"
        unset XDG_RUNTIME_DIR
    fi
done
