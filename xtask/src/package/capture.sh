#!/bin/sh
# Takes the pictures of the windows on a desktop in a new container of Fedora.
#
# usage: capture.sh gnome|plasma SYSTEM
#
# /checks/pictures is the test of the shell. SYSTEM goes into the names of the
# pictures, which are in /kept/pictures afterwards.
set -u
. /etc/os-release
here=$(dirname "$0")
mkdir -m 777 /kept
if ! sh "$here/desktop.sh" "$1" adwaita-icon-theme google-noto-sans-fonts google-noto-sans-mono-fonts \
    gtk4 libadwaita >/kept/install.log 2>&1; then
    echo "FAILED to install the desktop"
    tail -n 40 /kept/install.log
    exit 1
fi
echo "system $PRETTY_NAME"
case $1 in
gnome) gnome-shell --version | sed 's/^/desktop /' ;;
plasma) rpm -q --queryformat 'desktop KDE Plasma %{VERSION}\n' plasma-workspace ;;
esac
cat >/usr/bin/take-picture <<END
#!/bin/sh
exec sh $here/session.sh picture "\${1%.png}"
END
chmod 755 /usr/bin/take-picture
useradd --create-home me
runuser -u me -- env -i HOME=/home/me USER=me PATH="$PATH" LC_ALL=C.UTF-8 KEEP=/kept \
    VIARETO_TEST_SCREEN=1 VIARETO_TEST_BUS=1 VIARETO_TEST_CAMERA=/usr/bin/take-picture \
    timeout 600 sh "$here/session.sh" "$1" "$here/pictures" pictures /kept/pictures "$2" ||
    echo "FAILED to take every picture"
