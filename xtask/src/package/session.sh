#!/bin/sh
# Runs a command in a session of a desktop that needs no screen and no
# graphics card.
#
# usage: session.sh x11|gnome|plasma COMMAND [ARGUMENT...]
#        session.sh picture FILE      takes a picture of the session around it
#
# What the programs of the session say goes to $KEEP/session.log. The picture is
# FILE.png, and FILE.xwd under X11, where no other program is needed for it.
set -u

picture() {
    case $SESSION in
    x11) cp "$XDG_RUNTIME_DIR/screen/Xvfb_screen0" "$1.xwd" ;;
    gnome)
        gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot \
            --method org.gnome.Shell.Screenshot.Screenshot false false "$1.png" >/dev/null
        ;;
    plasma) WAYLAND_DISPLAY=$AROUND grim "$1.png" ;;
    esac
}
wait_for() {
    for _ in $(seq 150); do
        "$@" >/dev/null 2>&1 && return 0
        sleep 0.2
    done
    echo "FAILED to start the session $SESSION"
    tail -n 40 "$KEEP/session.log" | sed 's/^/    /'
    exit 1
}
# What the programs that the bus starts have to know.
tell_the_bus() { dbus-update-activation-environment --all 2>/dev/null; }
is_without_overview() {
    shell="gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method"
    $shell org.freedesktop.DBus.Properties.Set org.gnome.Shell OverviewActive '<false>' &&
        sleep 1 &&
        $shell org.freedesktop.DBus.Properties.Get org.gnome.Shell OverviewActive | grep false
}
has_plain_desktop() {
    gdbus call --session --dest org.kde.plasmashell --object-path /PlasmaShell \
        --method org.kde.PlasmaShell.evaluateScript 'for (const desktop of desktops()) {
            desktop.wallpaperPlugin = "org.kde.color";
            desktop.currentConfigGroup = ["Wallpaper", "org.kde.color", "General"];
            desktop.writeConfig("Color", "61,110,165");
        }
        print("desktops: " + desktops().length);' | grep 'desktops: [1-9]'
}
# These desktops want to know about the login, and a container has none.
login() {
    DBUS_SYSTEM_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/system
    export DBUS_SYSTEM_BUS_ADDRESS
    cat >"$XDG_RUNTIME_DIR/system.conf" <<END
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>system</type><listen>$DBUS_SYSTEM_BUS_ADDRESS</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/>
<allow own="*"/></policy></busconfig>
END
    dbus-daemon --config-file="$XDG_RUNTIME_DIR/system.conf" --fork
    python3 -m dbusmock --system --template logind >>"$KEEP/session.log" 2>&1 &
    wait_for gdbus wait --system --timeout 1 org.freedesktop.login1
}

if [ "$1" = picture ]; then
    picture "$2"
    exit
fi
if [ "${SESSION:-}" = "" ]; then
    SESSION=$1
    shift
    XDG_RUNTIME_DIR=$HOME/run
    LIBGL_ALWAYS_SOFTWARE=1
    export SESSION XDG_RUNTIME_DIR LIBGL_ALWAYS_SOFTWARE KEEP
    mkdir -p "$KEEP"
    mkdir -m 700 "$XDG_RUNTIME_DIR"
    # A desktop tells the bus where the display is, so the bus is inside.
    case $SESSION in
    x11)
        mkdir "$XDG_RUNTIME_DIR/screen"
        exec xvfb-run -a -s "-screen 0 1400x1000x24 -fbdir $XDG_RUNTIME_DIR/screen" \
            dbus-run-session -- sh "$0" "$@" 2>>"$KEEP/session.log"
        ;;
    gnome | plasma) exec dbus-run-session -- sh "$0" "$@" 2>>"$KEEP/session.log" ;;
    esac
    echo "FAILED to know the session $SESSION"
    exit 1
fi

case $SESSION in
gnome)
    export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-9
    login
    gsettings set org.gnome.shell welcome-dialog-last-shown-version 99
    # It would say that it cannot lock the screen.
    gsettings set org.gnome.desktop.notifications show-banners false
    gnome-shell --headless --virtual-monitor 1400x1000 --unsafe-mode --wayland-display "$WAYLAND_DISPLAY" \
        >>"$KEEP/session.log" 2>&1 &
    wait_for gdbus wait --session --timeout 1 org.gnome.Shell.Screenshot
    # It starts with the overview of all windows.
    wait_for is_without_overview
    ;;
plasma)
    export XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 XDG_SESSION_TYPE=wayland
    # Without its menu, KDE knows no program that could open a link.
    export XDG_MENU_PREFIX=plasma-
    login
    # KWin gives its pictures to few programs. So it is a window of Sway, which
    # takes them.
    cat >"$XDG_RUNTIME_DIR/sway.conf" <<END
output HEADLESS-1 resolution 1400x1000
default_border none
END
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
        sway -c "$XDG_RUNTIME_DIR/sway.conf" >>"$KEEP/session.log" 2>&1 &
    export AROUND=wayland-1
    wait_for test -S "$XDG_RUNTIME_DIR/$AROUND"
    # KWin would start the portals of the desktop before they have a display.
    WAYLAND_DISPLAY=$AROUND KWIN_COMPOSE=Q QT_NO_XDG_DESKTOP_PORTAL=1 kwin_wayland --width 1400 --height 1000 --socket wayland-9 \
        --no-lockscreen >>"$KEEP/session.log" 2>&1 &
    export WAYLAND_DISPLAY=wayland-9 QT_QPA_PLATFORM=wayland
    wait_for test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
    tell_the_bus
    plasmashell --no-respawn >>"$KEEP/session.log" 2>&1 &
    # A picture with the wallpaper would be ten times as large.
    wait_for has_plain_desktop
    ;;
esac
tell_the_bus
export IN_SESSION=1
"$@"
