#!/bin/bash
# Hyprland with a virtual graphics device, inside a container of openSUSE.
export DEBIAN_FRONTEND=noninteractive; mkdir -p pics; echo 'Acquire::http::Timeout "20"; Acquire::Retries "3";' | sudo tee /etc/apt/apt.conf.d/99slow >/dev/null; timeout 300 sudo apt-get update -qq
timeout 900 sudo apt-get install -y -qq --no-install-recommends libgtk-4-dev libadwaita-1-dev desktop-file-utils > apt.log 2>&1; tail -1 apt.log
cargo build -q -p viareto -p viareto-cli; echo "built $?"
sudo modprobe vgem; sudo modprobe vkms; ls -la /dev/dri; sudo chmod a+rw /dev/dri/*
for c in /sys/class/drm/card?; do echo "$c $(readlink -f $c/device/driver)" $(cat $c/device/uevent | head -2); done; CARDS=$(for c in /dev/dri/card*; do echo -n "--device $c "; done); VK=$(for c in /sys/class/drm/card?; do readlink -f $c | grep -q vkms && echo /dev/dri/$(basename $c); done | head -1); echo "vkms: $VK"
docker run -d --name suse --shm-size 1g --privileged -v /dev:/dev -v /run/udev:/run/udev:ro -v $PWD:/w opensuse/tumbleweed:latest sleep infinity | tail -1
docker exec suse sh -c 'for i in 1 2 3; do zypper -n -q install --no-recommends hyprland seatd sway labwc wlr-randr grim wtype MozillaFirefox libgtk4-layer-shell0 python3-gobject python3-gobject-Gdk python3-pip python313-pywayland python313-cffi python313-dbus-python wayland-devel dbus-1-daemon dbus-1-tools libgtk-4-1 libadwaita-1-0 typelib-1_0-Gtk-4_0 typelib-1_0-Adw-1 Mesa Mesa-dri Mesa-libEGL1 Mesa-libGL1 libgbm1 wayland-utils procps which libcap-progs desktop-file-utils adwaita-icon-theme glib2-tools dejavu-fonts ImageMagick > /tmp/z.log 2>&1 && break; done; tail -2 /tmp/z.log; pip3 install --break-system-packages -q --no-deps python-dbusmock 2>&1 | grep -v WARN; rpm -q hyprland seatd; useradd -m me; mkdir -p /opt/viareto /opt/kwin; cp /w/target/debug/viareto /w/target/debug/viareto-cli /opt/viareto/; cp -r /w/probe/pointer /opt/pointer; cp /w/probe/way/* /usr/local/bin/; cp $(readlink -f /usr/bin/sway) /opt/kwin/sway; chmod a+x /usr/local/bin/*; chmod a+rw /dev/dri/*; ls -la /dev/dri; setcap -r /usr/bin/Hyprland 2>/dev/null; true'
docker exec -d suse sh -c 'SEATD_VTBOUND=0 seatd -u me -l debug > /tmp/seatd.log 2>&1'; sleep 1
docker cp probe/way/in.sh suse:/usr/local/bin/in.sh
for dev in $VK $(ls /dev/dri/card* | grep -v "^$VK$"); do how=drm; R=d$(basename $dev); echo "######## $dev"; docker exec -d -u me -e HOW=$how -e AQ_DRM_DEVICES=$dev -e AQ_TRACE=1 suse /usr/local/bin/desk.sh hyprland $R; sleep 20
  docker exec -u me suse /usr/local/bin/in.sh $R 'export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); echo "$WAYLAND_DISPLAY"; ls $XDG_RUNTIME_DIR | tr "\n" " "; tail -25 $(find $T/run/hypr -name hyprland.log) | cut -c1-200; tail -3 $T/shell.log | cut -c1-200; hyprctl monitors | head -4'
  if docker exec -u me suse /usr/local/bin/in.sh $R 'export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); hyprctl monitors | grep -q Monitor'; then
    docker exec -u me -e HOW=$how suse /usr/local/bin/in.sh $R 'export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); timeout 200 trial.sh; timeout 150 direct.sh; timeout 90 keys.sh; touch $T/stop' 2>&1 | grep -v 'WARNING\|CRITICAL\|^$' | cut -c1-200; docker cp suse:/tmp/trial-$R/pics pics/$R; break; fi
  docker exec -u me suse touch /tmp/trial-$R/stop; sleep 3; done
docker exec suse tail -15 /tmp/seatd.log
exit 0
