#!/bin/bash
# desk.sh KIND RUN: a compositor inside a headless sway, for a trial. Runs as "me". Everything is in a new folder of the run.
KIND=$1; [ "$HOW" = nested ] && export HOST=gles2 WLR_RENDERER_ALLOW_SOFTWARE=1; T=/tmp/trial-$2; mkdir -p $T/run; chmod 700 $T/run
export HOME=/home/me LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=$T/run XDG_SESSION_TYPE=wayland MOZ_ENABLE_WAYLAND=1 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1 T KIND
unset DISPLAY WAYLAND_DISPLAY; export PATH=/opt/kwin:$PATH
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
case $KIND in gnome) export XDG_CURRENT_DESKTOP=GNOME;; kde|kde63) export XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true KDE_SESSION_VERSION=6;; cosmic) export XDG_CURRENT_DESKTOP=COSMIC;; *) export XDG_CURRENT_DESKTOP=$KIND;; esac
dbus-daemon --session --address=$DBUS_SESSION_BUS_ADDRESS --nofork >$T/dbus.log 2>&1 &
export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/system
cat > $T/system.conf <<C
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>system</type><listen>$DBUS_SYSTEM_BUS_ADDRESS</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
C
dbus-daemon --config-file=$T/system.conf --nofork >$T/system.log 2>&1 & sleep 0.5
python3 -m dbusmock --system --template logind >$T/logind.log 2>&1 & sleep 1
printf 'output HEADLESS-1 resolution 1400x1000\noutput * bg #4a6a8a solid_color\ndefault_border none\nseat * hide_cursor 0\nfocus_on_window_activation %s\n' "${ACTIVATE:-smart}" > $T/sway.conf
[ $KIND = sway -o $KIND = kde ] || printf 'for_window [app_id=".*"] fullscreen enable\n' >> $T/sway.conf
if [ "$HOW" = drm ]; then
  : > $T/hypr.lua; export GSK_RENDERER=cairo GDK_DISABLE=gl,dmabuf,vulkan
  LIBSEAT_BACKEND=seatd SEATD_SOCK=/run/seatd.sock Hyprland -c $T/hypr.lua >$T/shell.log 2>&1 & W=wayland-1; sleep 5
elif [ "$HOW" = headless ]; then
  printf 'monitor=,1400x1000,0x0,1\nmisc {\n disable_hyprland_logo=true\n disable_splash_rendering=true\n}\necosystem {\n no_update_news=true\n no_donation_nag=true\n}\nanimations {\n enabled=false\n}\n' > $T/hypr.conf
  AQ_TRACE=1 HYPRLAND_HEADLESS_ONLY=1 Hyprland -c $T/hypr.conf >$T/shell.log 2>&1 & W=nested; sleep 6; export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); hyprctl output create headless
elif [ $KIND = gnome ]; then
  gsettings set org.gnome.shell welcome-dialog-last-shown-version 99; gsettings set org.gnome.shell enabled-extensions "[]"; gsettings set org.gnome.desktop.background picture-uri ""; gsettings set org.gnome.desktop.background primary-color "#4a6a8a"
  gnome-shell --headless --no-x11 --virtual-monitor 1400x1000 --unsafe-mode --wayland-display wayland-9 >$T/shell.log 2>&1 & W=wayland-9
else
  if [ "$HOW" = nested ]; then mkdir -p $T/labwc; printf '<?xml version="1.0"?><labwc_config><windowRules><windowRule identifier="*"><action name="ToggleFullscreen"/></windowRule></windowRules></labwc_config>' > $T/labwc/rc.xml
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=gles2 labwc -C $T/labwc >$T/sway.log 2>&1 & sleep 3; [ -S $XDG_RUNTIME_DIR/wayland-1 ] || ln -s wayland-0 $XDG_RUNTIME_DIR/wayland-1; WAYLAND_DISPLAY=wayland-1 wlr-randr --output HEADLESS-1 --custom-mode 1400x1000
  else WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=${HOST:-pixman} sway -c $T/sway.conf >$T/sway.log 2>&1 & sleep 2; fi; export WAYLAND_DISPLAY=wayland-1; W=wayland-1
  case $KIND in
  kde) env -u WAYLAND_DISPLAY -u KDE_FULL_SESSION -u KDE_SESSION_VERSION KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KWIN_COMPOSE=${COMPOSE:-Q} kwin_wayland --virtual --width 1400 --height 1000 --socket wayland-7 --no-lockscreen $([ -n "$KEYS" ] || echo --no-global-shortcuts) >$T/shell.log 2>&1 || echo "kwin ended with $?" >> $T/shell.log & W=wayland-7;;
  kde63) KWIN_COMPOSE=$COMPOSE KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 kwin_wayland --width 1400 --height 1000 --socket wayland-7 --no-lockscreen $([ -n "$KEYS" ] || echo --no-global-shortcuts) >$T/shell.log 2>&1 || echo "kwin ended with $?" >> $T/shell.log & W=wayland-7;;
  labwc2) mkdir -p $T/run2; WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=2 WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman labwc >$T/shell.log 2>&1 & W=nested; export OUTER=wayland-0;;
  labwc) WLR_BACKENDS=wayland WLR_RENDERER=pixman labwc >$T/shell.log 2>&1 & W=nested;;
  niri) printf 'hotkey-overlay { skip-at-startup; }\n%s\n' "$NIRI" > $T/niri.kdl; niri -c $T/niri.kdl >$T/shell.log 2>&1 & W=nested;;
  cosmic) COSMIC_BACKEND=winit cosmic-comp >$T/shell.log 2>&1 & W=nested;;
  hyprland) printf 'monitor=,1400x1000,0x0,1\nmisc {\n disable_hyprland_logo=true\n disable_splash_rendering=true\n%s\n}\necosystem {\n no_update_news=true\n no_donation_nag=true\n}\nanimations {\n enabled=false\n}\n' "$HYPR" > $T/hypr.conf; Hyprland --i-am-really-stupid -c $T/hypr.conf >$T/shell.log 2>&1 & W=nested;;
  esac
fi
sleep 5; [ "$HOW" = headless ] && W=wayland-1; [ "$HOW" = nested ] && KEEP='! -name wayland-1 ! -name wayland-0'; [ $W = nested ] && W=$(cd $XDG_RUNTIME_DIR; find . -maxdepth 1 -name 'wayland-?' ${KEEP:-! -name wayland-1} -printf '%f\n' | head -1)
export SWAYSOCK=$(find $XDG_RUNTIME_DIR -name 'sway-ipc*' | head -1) NIRI_SOCKET=$(find $XDG_RUNTIME_DIR -name 'niri*.sock' | head -1) HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr 2>/dev/null | head -1); export WAYLAND_DISPLAY=$W; export -p | grep -v 'LS_COLORS\|OLDPWD\|SHLVL\|PWD' > $T/env; dbus-update-activation-environment --all 2>/dev/null
while [ ! -e $T/stop ]; do sleep 0.3; done; kill $(jobs -p)
