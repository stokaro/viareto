#!/bin/bash
# bash reglin.sh ID...: the browsers of Flathub, one after another: the desktop entry, the version and the folder with the profiles.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; . /etc/os-release; echo "$PRETTY_NAME"
sudo apt-get update -qq; sudo apt-get install -y -qq flatpak dbus-user-session xvfb xdg-desktop-portal xdg-desktop-portal-gtk > t/apt.txt 2>&1
sudo loginctl enable-linger $USER; export XDG_RUNTIME_DIR=/run/user/$(id -u); for i in 1 2 3 4 5 6 7 8; do [ -S $XDG_RUNTIME_DIR/bus ] && break; sleep 1; done; export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
export DISPLAY=:77; (Xvfb :77 -screen 0 1280x800x24 > /dev/null 2>&1 &); sleep 2; systemctl --user import-environment DISPLAY
flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
lists() { find $HOME/.var/app $HOME/snap $HOME/.config $HOME/.mozilla $HOME/.cache $HOME/.local/share -maxdepth 8 \( -name 'Local State' -o -name profiles.ini \) 2>/dev/null | sort; }
for id in $IDS; do
  case $id in
  snap:*) n=${id#snap:}; sudo snap install $n > t/$n.txt 2>&1 || { echo "$id | not installed: $(tail -1 t/$n.txt)"; continue; }; v=$(snap list $n | awk 'END{print $2}'); e=$(ls /var/lib/snapd/desktop/applications | grep "^${n}_" | tr '\n' ' '); run="systemd-run --user --scope snap run $n";;
  *) flatpak --user install -y --noninteractive flathub $id > t/$id.txt 2>&1 || { echo "$id | not installed: $(tail -1 t/$id.txt)"; continue; }; v=$(flatpak --user info $id | awk '/Version:/{print $2}'); e=$(ls $HOME/.local/share/flatpak/exports/share/applications | grep "$id" | tr '\n' ' '); run="flatpak --user run $id";;
  esac
  lists > t/l0.txt; timeout 45 $run about:blank > t/run.txt 2>&1 & for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do sleep 2; lists > t/l1.txt; cmp -s t/l0.txt t/l1.txt || break; done; sleep 2; lists > t/l1.txt
  echo "$id | $e| $v | $(comm -13 t/l0.txt t/l1.txt | sed "s|$HOME/||" | tr '\n' ';')"
  case $id in snap:*) sudo snap remove --purge ${id#snap:} > /dev/null 2>&1;; *) flatpak --user kill $id 2>/dev/null; flatpak --user uninstall -y --noninteractive $id > /dev/null 2>&1; rm -rf t/run.txt;; esac
done; exit 0
