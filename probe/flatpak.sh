#!/bin/bash
# The start at login from a real Flatpak sandbox, on a disposable Linux of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1
if [ -z "$INSIDE" ]; then
  mkdir -p pics t crates/system/examples; . /etc/os-release; echo "== $PRETTY_NAME"
  sudo apt-get update -q > t/apt.log 2>&1; sudo apt-get install --yes --no-install-recommends flatpak bubblewrap xdg-desktop-portal xdg-desktop-portal-gnome gnome-shell dbus-daemon dbus-user-session libgtk-4-dev libadwaita-1-dev adwaita-icon-theme python3-dbusmock gsettings-desktop-schemas >> t/apt.log 2>&1 || tail -5 t/apt.log
  dpkg -l | awk '/xdg-desktop-portal|gnome-shell |^ii  flatpak /{print "  "$2, $3}'
  cat > crates/system/examples/login.rs <<'R'
use viareto_core::ports::Startup as _;
fn main() {
    let item = viareto_system::LoginItem::new("/app/bin/viareto".into());
    match std::env::args().nth(1).as_deref() {
        Some("on") => println!("  on: {:?}", item.start_at_login(true)),
        Some("off") => println!("  off: {:?}", item.start_at_login(false)),
        _ => println!("  state: {:?}", item.at_login()),
    }
}
R
  cargo build -q -p viareto -p viareto-cli && cargo build -q -p viareto-system --example login || exit 1
  flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  for V in 50 49 48; do flatpak install --user -y --noninteractive flathub org.gnome.Platform//$V > t/runtime.log 2>&1 && break; done; echo "  runtime $V: $(tail -1 t/runtime.log)"
  A=t/app; mkdir -p $A/files/bin $A/files/share/applications $A/export $A/var/tmp; cp target/debug/viareto target/debug/viareto-cli target/debug/examples/login $A/files/bin/
  printf '[Application]\nname=com.stokaro.viareto\nruntime=org.gnome.Platform/x86_64/%s\nsdk=org.gnome.Sdk/x86_64/%s\ncommand=viareto\n' $V $V > $A/metadata
  printf '[Desktop Entry]\nType=Application\nName=Viareto\nExec=viareto %%u\nCategories=Network;\n' > $A/files/share/applications/com.stokaro.viareto.desktop
  flatpak build-finish $A --command=viareto --share=network --share=ipc --socket=wayland --socket=fallback-x11 2>&1 | tail -2
  flatpak build-export -q t/repo $A 2>&1 | tail -2; flatpak install --user -y --noninteractive --no-gpg-verify ./t/repo com.stokaro.viareto 2>&1 | tail -2
  flatpak remote-add --user --no-gpg-verify own t/repo 2>&1; flatpak install --user -y --noninteractive own com.stokaro.viareto 2>&1 | tail -2; flatpak list --user | cut -c1-150
  sudo sysctl -q kernel.apparmor_restrict_unprivileged_userns=0
  export XDG_RUNTIME_DIR=$PWD/t/run; mkdir -p -m 700 $XDG_RUNTIME_DIR; INSIDE=1 exec dbus-run-session -- bash probe/flatpak.sh
fi
export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland LIBGL_ALWAYS_SOFTWARE=1 XDG_DATA_DIRS="$HOME/.local/share/flatpak/exports/share:/usr/local/share:/usr/share"
gsettings set org.gnome.shell welcome-dialog-last-shown-version 99
python3 -m dbusmock --session --template logind > t/logind.log 2>&1 & sleep 1
gnome-shell --headless --virtual-monitor 1280x900 --unsafe-mode --wayland-display wayland-9 > t/shell.log 2>&1 & sleep 10; export WAYLAND_DISPLAY=wayland-9
[ -S $XDG_RUNTIME_DIR/wayland-9 ] || { echo "no shell"; tail -5 t/shell.log; }
dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_RUNTIME_DIR XDG_SESSION_TYPE XDG_DATA_DIRS
login() { flatpak run --user --command=login com.stokaro.viareto "$@" 2>&1 | tail -4; }
host() { find ~/.config/autostart -name '*.desktop' -exec cat {} + 2>/dev/null | sed 's/^/    /' | grep . || echo "    the desktop has no entry"; }
windows() { gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell -m org.gnome.Shell.Eval 'global.get_window_actors().map(a => a.meta_window.get_title()).join(", ")' 2>&1 | cut -c1-200; }
echo "== the sandbox"; flatpak run --user --command=sh com.stokaro.viareto -c 'head -4 /.flatpak-info; viareto-cli --version; ls /app/bin'
echo "== at first"; login; host
echo "== on"; login on; host; login
echo "== off"; login off; host; login
echo "== on again, and the command of the entry"; login on > /dev/null; mkdir -p ~/.var/app/com.stokaro.viareto/config/viareto; E=$(sed -n 's/^Exec=//p' ~/.config/autostart/com.stokaro.viareto.desktop); echo "  $E"; (sh -c "$E" > t/viareto.log 2>&1 &); sleep 8; flatpak ps --columns=application,pid 2>&1; windows; cat t/viareto.log | head -5
echo "== a second start"; flatpak run --user com.stokaro.viareto > t/second.log 2>&1 & sleep 6; windows; head -3 t/second.log
echo "== the user forbids it"; login off > /dev/null; flatpak permission-set background background com.stokaro.viareto no; login on; host; login
echo "== the portal"; busctl --user --no-pager introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Background 2>&1 | head -5
gdbus introspect --session -d org.freedesktop.portal.Desktop -o /org/freedesktop/portal/desktop 2>/dev/null | grep -A1 'interface org.freedesktop.portal' | grep interface | tr -d '{' | tr -s ' ' | tr '\n' ' '
cp t/shell.log pics/; kill $(jobs -p) 2>/dev/null; exit 0
