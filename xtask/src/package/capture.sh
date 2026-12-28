#!/bin/sh
# Takes the pictures of the windows on a desktop in a new container.
#
# usage: capture.sh gnome|plasma SYSTEM
#
# The shell and application tests share the same desktop. SYSTEM goes into
# the names of the pictures, which are in /kept/pictures afterwards.
set -u
export LC_ALL=C.UTF-8
. /etc/os-release
here=$(dirname "$0")
. "$here/patiently.sh"
mkdir -m 777 /kept
case $1 in
gnome) set -- "$1" "$2" google-noto-sans-fonts google-noto-sans-mono-fonts \
    google-noto-sans-arabic-fonts gtk4 libadwaita ;;
plasma)
    set -- "$1" "$2" fonts-hack fonts-noto-core fonts-noto-mono libadwaita-1-0 libgtk-4-1 \
        xvfb xauth x11-utils x11-xserver-utils openbox scrot \
        kde-style-breeze libqt6test6 qt6-wayland qml6-module-qtquick-controls \
        qml6-module-qtcore qml6-module-qtquick-dialogs qml6-module-org-kde-kquickcontrols \
        qml6-module-org-kde-kirigamiaddons-components qml6-module-org-kde-layershell \
        qml6-module-org-kde-kwindowsystem \
        qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window \
        qml6-module-qtqml-workerscript qml6-module-org-kde-kirigami qml6-module-org-kde-desktop
    ;;
esac
desktop=$1
system=$2
shift 2
if ! patiently sh "$here/desktop.sh" "$desktop" adwaita-icon-theme "$@" >/kept/install.log 2>&1; then
    echo "FAILED to install the desktop"
    tail -n 40 /kept/install.log
    exit 1
fi
echo "system $PRETTY_NAME"
case $desktop in
gnome) gnome-shell --version | sed 's/^/desktop /' ;;
plasma) dpkg-query --show --showformat 'desktop KDE Plasma ${source:Upstream-Version}\n' plasma-workspace ;;
esac
cat >/usr/bin/take-picture <<END
#!/bin/sh
exec sh $here/session.sh picture "\${1%.png}"
END
chmod 755 /usr/bin/take-picture
cat >"$here/both.sh" <<'END'
set -e
/checks/pictures "$@"
/checks/translated "$@"
if [ "$SESSION" = plasma ]; then
    # A private home for the dialog tests. The sample app has no action.
    mkdir -p "$HOME/.local/share/applications" "$HOME/Documents"
    cat > "$HOME/.local/share/applications/viareto-example.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Example Chat
Exec=/usr/bin/true
Icon=mail-message-new
DESKTOP
    export VIARETO_TEST_KDE_DIALOGS=1 VIARETO_TEST_KDE_POINTER=1
    export QT_QUICK_BACKEND=software
    # A binding error while attaching a drawer can be gone by the
    # time the camera sees the window. Keep the diagnostics as well.
    translated_windows() {
        log="$HOME/qt-translated.log"
        if ! /checks/qt-translated pictures "$1" "$2" 2>"$log"; then
            cat "$log" >&2
            exit 1
        fi
        cat "$log" >&2
        if grep -Eq 'qrc:.*(TypeError|ReferenceError):' "$log"; then
            echo "FAILED a QML binding in the translated windows"
            exit 1
        fi
    }
    # XTest must never run on the surrounding desktop. A new Xvfb owns
    # the keyboard and pointer. The panel still uses our Plasma session bus.
    cat > "$HOME/take-x11" <<'CAMERA'
#!/bin/sh
exec scrot --pointer --overwrite "$1"
CAMERA
    chmod 755 "$HOME/take-x11"
    cat > "$HOME/test-x11" <<'PRIVATE'
set -eu
unset WAYLAND_DISPLAY VIARETO_TEST_KDE_POINTER
export XDG_SESSION_TYPE=x11 QT_QPA_PLATFORM=xcb VIARETO_TEST_KDE_X11="$DISPLAY"
export VIARETO_TEST_CAMERA="$HOME/take-x11"
openbox >"$HOME/openbox.log" 2>&1 &
wm=$!
trap 'kill "$wm" 2>/dev/null || true' EXIT
for n in $(seq 1 80); do
    if xprop -root _NET_SUPPORTING_WM_CHECK | grep -q 'window id'; then
        xsetroot -solid '#3d6c9e' -cursor_name left_ptr
        /checks/kirigami pictures "$1" "$2"
        if [ "$2" = dark ]; then
            VIARETO_TEST_PLASMA=1 QT_SCALE_FACTOR=1.5 /checks/kirigami
        fi
        exit 0
    fi
    sleep .1
done
cat "$HOME/openbox.log"
exit 1
PRIVATE
    x11_windows() {
        xvfb-run -a -s '-screen 0 1400x1000x24 -noreset' sh "$HOME/test-x11" "$1" "$2"
    }
    plasma-apply-colorscheme BreezeLight
    /checks/kirigami pictures "$2" light
    translated_windows "$2" light
    x11_windows "$2" light
    plasma-apply-colorscheme BreezeDark
    /checks/kirigami pictures "$2" dark
    translated_windows "$2" dark
    x11_windows "$2" dark
    VIARETO_TEST_PACKED=1 /checks/qt-click --test-threads=1
fi
END
useradd --create-home me
runuser -u me -- env -i HOME=/home/me USER=me PATH="$PATH" LC_ALL=C.UTF-8 KEEP=/kept \
    VIARETO_TEST_SCREEN=1 VIARETO_TEST_BUS=1 VIARETO_TEST_CAMERA=/usr/bin/take-picture \
    timeout 600 sh "$here/session.sh" "$desktop" sh "$here/both.sh" pictures /kept/pictures "$system" ||
    echo "FAILED to take every picture"
