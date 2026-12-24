#!/bin/sh
# Installs what session.sh needs for a desktop, in a container of Fedora.
#
# usage: desktop.sh gnome|plasma [PACKAGE...]
set -eu
session=$1
shift
case $session in
gnome) set -- "$@" gnome-shell ;;
plasma) set -- "$@" grim kde-cli-tools kwin-wayland plasma-workspace sway ;;
esac
# Without a graphics card, Mesa draws with the processor.
dnf install -qy --setopt=install_weak_deps=False "$@" dbus-daemon dbus-tools glib2 libcap \
    mesa-dri-drivers mesa-libEGL mesa-libgbm procps-ng python3-dbusmock util-linux xdg-utils
# A container may not raise the priority of a program, and then these would not
# start.
[ "$session" != plasma ] || setcap -r "$(command -v kwin_wayland)" -r "$(command -v sway)"
