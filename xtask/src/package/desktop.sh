#!/bin/sh
# Installs what session.sh needs for a desktop: GNOME in a container of Fedora,
# Plasma in one of Ubuntu.
#
# usage: desktop.sh gnome|plasma [PACKAGE...]
set -eu
export DEBIAN_FRONTEND=noninteractive
session=$1
shift
# Without a graphics card, Mesa draws with the processor.
case $session in
gnome)
    dnf install -qy --setopt=install_weak_deps=False "$@" dbus-daemon dbus-tools glib2 gnome-shell \
        mesa-dri-drivers mesa-libEGL mesa-libgbm procps-ng python3-dbusmock util-linux xdg-utils
    ;;
plasma)
    # KWin 6.8 draws nothing without a graphics card. This system has an older
    # one. The two packages for GTK give its programs the icons of KDE.
    apt-get update -q
    apt-get install -qy --no-install-recommends "$@" at-spi2-core breeze dbus-bin dbus-daemon grim \
        kactivitymanagerd kde-cli-tools kde-config-gtk-style kwin-wayland libcap2-bin libglib2.0-bin \
        plasma-desktop plasma-workspace procps python3-dbusmock sway util-linux \
        xdg-desktop-portal-gtk xdg-desktop-portal-kde xdg-utils
    # A container may not raise the priority of a program, and then these would
    # not start.
    for program in kwin_wayland sway; do
        file=$(command -v $program)
        [ -z "$(getcap "$file")" ] || setcap -r "$file"
    done
    ;;
esac
