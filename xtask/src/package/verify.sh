#!/bin/sh
# Installs a package of Viareto in a new container, looks at what the system
# makes of it, opens links, removes it and looks for what is left.
#
# usage: verify.sh VERSION SESSION gtk|plasma|both PACKAGE [SHELL...]
#
# SESSION is x11 for a desktop without a name, gnome or plasma. The last two are
# large, and only open links: the other checks are the same with each.
# What explains a failure is in /kept afterwards.
#
# Each line "ok WHAT" or "FAILED WHAT" is one check. Lines after "FAILED" say why.
set -u
export LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive
version=$1
session=$2
shells=$3
shift 3
package=$1
case $shells in
gtk) expected=gtk ;;
plasma | both) expected=plasma ;;
*) echo "FAILED to know the shell"; exit 1 ;;
esac
here=$(dirname "$0")
id=com.stokaro.viareto
. /etc/os-release
. "$here/patiently.sh"
case $session in
gnome) echo "system $PRETTY_NAME, GNOME" ;;
plasma) echo "system $PRETTY_NAME, KDE Plasma" ;;
*) echo "system $PRETTY_NAME" ;;
esac
mkdir -m 777 /kept

step() {
    what=$1
    shift
    if output=$("$@" 2>&1); then
        echo "ok $what"
    else
        echo "FAILED $what"
        printf '%s\n' "$output" | tail -n 60 | sed 's/^/    /'
        return 1
    fi
}

# Only what a package needs comes with it. The tools for the checks come later,
# so that they cannot bring a library that the package forgot.
debian_install() { apt-get update -q && apt-get install -qy --no-install-recommends "$@"; }
debian_tools() {
    debian_install dbus-daemon && apt-get install -qy --no-install-recommends \
        appstream desktop-file-utils fonts-dejavu-core libglib2.0-bin lintian procps \
        shared-mime-info xauth xdg-utils xvfb
}
debian_remove() { apt-get purge -qy viareto "viareto-$shells"; }
debian_files() { dpkg -L viareto "viareto-$shells"; }
# The images of Ubuntu leave the documentation out when they install a package.
debian_content() { dpkg-deb -x "$1" "/tmp/$2" && find "/tmp/$2"; }
debian_checker() { lintian --allow-root --fail-on error,warning --info "$@"; }

fedora_install() { dnf install -qy --setopt=install_weak_deps=False "$@"; }
fedora_tools() {
    fedora_install appstream dbus-daemon dejavu-sans-fonts desktop-file-utils findutils glib2 procps-ng \
        rpmlint shared-mime-info xdg-utils xorg-x11-server-Xvfb xorg-x11-xauth util-linux
}
fedora_remove() { dnf remove -qy --no-autoremove viareto "viareto-$shells"; }
fedora_files() { rpm -ql viareto "viareto-$shells"; }
fedora_content() { rpm -ql "$2"; }
fedora_checker() { rpmlint "$@"; }

suse_install() {
    zypper --quiet --non-interactive --no-gpg-checks install --no-recommends "$@"
}
suse_tools() {
    suse_install AppStream dbus-1-daemon dejavu-fonts desktop-file-utils findutils glib2-tools procps \
        shared-mime-info util-linux xauth xdg-utils xorg-x11-server-Xvfb xvfb-run
}
suse_remove() { zypper --quiet --non-interactive remove viareto "viareto-$shells"; }
suse_files() { rpm -ql viareto "viareto-$shells"; }
suse_content() { rpm -ql "$2"; }
suse_checker() { true; }

case $ID in
debian | ubuntu) family=debian ;;
fedora) family=fedora ;;
opensuse*) family=suse ;;
*)
    echo "FAILED to know $ID"
    exit 1
    ;;
esac

# A display, tools or a full desktop can pull in extra libraries.
# Check what the installation itself needed first.
installed_toolkits() {
    libraries=$(ldconfig -p) || return 1
    case $shells in
    gtk) unwanted='libQt6(Core|Quick)' ;;
    plasma) unwanted='lib(adwaita-1|gtk-4)' ;;
    both) echo "$libraries" | grep -q libadwaita-1 && echo "$libraries" | grep -q libQt6Quick
        return $? ;;
    esac
    if echo "$libraries" | grep -E "$unwanted"; then return 1; fi
}
has_libraries() {
    for program in "$@"; do
        linked=$(ldd "$program") || return 1
        missing=$(echo "$linked" | grep 'not found')
        [ -z "$missing" ] || { echo "$program: $missing"; return 1; }
    done
}
says_version() {
    for program in "$@"; do
        said=$("$program" --version) || return 1
        [ "${said##* }" = "$version" ] || { echo "$program says $said"; return 1; }
    done
}
is_valid_entry() {
    said=$(desktop-file-validate "/usr/share/applications/$id.desktop") && [ -z "$said" ] ||
        { echo "$said"; return 1; }
}
is_listed() { gio mime x-scheme-handler/https | grep "$id.desktop"; }
is_not_listed() { ! grep -rs "$id" /usr/share/applications /etc/xdg; }
is_known_file() {
    echo '{}' >/tmp/some.viareto-rules
    gio info -a standard::content-type /tmp/some.viareto-rules | grep application/x-viareto-rules
}
# KDE runs the script, which says what is missing without a socket.
is_in_the_share_menu() {
    menu=/usr/share/kpackage/Purpose/$id
    grep -qF '"ShareUrl"' "$menu/metadata.json" || return 1
    said=$("$menu/contents/code/main.sh" 2>&1)
    [ "$said" = "viareto: KDE's share menu names no socket" ] || { echo "$said"; return 1; }
}
check_programs() {
    dir=$1
    set -- "$dir/viareto" "$dir/viareto-cli"
    if [ "$shells" != plasma ]; then set -- "$@" "$dir/viareto-gtk"; fi
    if [ "$shells" != gtk ]; then set -- "$@" "$dir/viareto-plasma"; fi
    step "every library is there" has_libraries "$@"
    step "the programs start" says_version "$@"
}
# The programs for Linux have no code under the other license.
has_notices() {
    "$@" >/tmp/content-files || return 1
    for name in LICENSE NOTICE THIRD_PARTY_NOTICES.md licenses/dependencies.md; do
        found=$(grep "/$name\$" /tmp/content-files | head -n 1)
        [ -s "$found" ] || { echo "there is no $name"; return 1; }
    done
    ! grep PolyForm /tmp/content-files
}
is_gone() {
    command -v find || return 1
    left=$(while read -r file; do [ -d "$file" ] || [ ! -e "$file" ] || echo "$file"; done </tmp/files)
    left=$left$(find /usr /etc /opt /var/lib -name '*viareto*')
    [ -z "$left" ] || { echo "$left"; return 1; }
}
# Two browsers that write down what they get and end, and a user who has them.
prepare() {
    for name in first second; do
        cat >/usr/bin/$name-browser <<END &&
#!/bin/sh
for link; do echo "$name \$link" >>/tmp/links.log; done
END
            chmod 755 /usr/bin/$name-browser &&
            cat >/usr/share/applications/$name-browser.desktop <<END || return 1
[Desktop Entry]
Type=Application
Name=The $name test browser
Exec=/usr/bin/$name-browser %U
MimeType=x-scheme-handler/http;x-scheme-handler/https;
END
    done
    update-desktop-database /usr/share/applications && useradd --create-home me
}
as_me() { runuser -u me -- env -i HOME=/home/me USER=me PATH="$PATH" LC_ALL=C.UTF-8 KEEP=/kept "$@"; }
# Only the package went, and nobody has told Viareto before.
opens_in_the_browser_from_before() {
    as_me timeout 40 gio open https://a.example/after
    for _ in $(seq 50); do
        grep -qxF "second https://a.example/after" /tmp/links.log && return 0
        sleep 0.2
    done
    cat /tmp/links.log /home/me/.config/mimeapps.list
    return 1
}
click() {
    as_me env EXPECT_SHELL="$expected" QT_QUICK_BACKEND=software timeout 300 sh "$here/click.sh" "$session" "$@" || echo "FAILED to finish opening links"
}

if [ "${package##*.}" = gz ]; then
    libraries() {
        case $shells in
        gtk) debian_install libadwaita-1-0 ;;
        plasma)
            set --
            while IFS= read -r dependency; do set -- "$@" "$dependency"; done <"$here/plasma.txt"
            debian_install "$@"
            ;;
        esac
    }
    unpack() {
        mkdir -p /home/me/.local/opt && tar -xzf "$package" -C /home/me/.local/opt &&
            chown -R me /home/me/.local
    }
    step "the libraries come from the distribution" patiently libraries || exit 1
    step "the requested toolkits" installed_toolkits
    step "the tools for the checks" patiently debian_tools || exit 1
    step "two browsers and a user" prepare || exit 1
    step "unpack" unpack || exit 1
    folder=$(find /home/me/.local/opt -mindepth 1 -maxdepth 1)
    check_programs "$folder"
    step "the notices are there" has_notices find "$folder"
    click archive "$folder"
    exit 0
fi

step "install" patiently ${family}_install "$@" || exit 1
step "the requested toolkits" installed_toolkits
check_programs /usr/bin
if [ "$session" != x11 ]; then
    step "the desktop" patiently sh "$here/desktop.sh" "$session" || exit 1
    step "two browsers and a user" prepare || exit 1
    click package
    exit 0
fi
${family}_files >/tmp/files
step "the notices are in the common package" has_notices ${family}_content "$package" viareto
step "the notices are in the shell package" has_notices ${family}_content "$2" "viareto-$shells"
step "the tools for the checks" patiently ${family}_tools || exit 1
[ $family = suse ] || step "the checker of the distribution" ${family}_checker "$@"
step "the desktop entry is valid" is_valid_entry
step "the AppStream data is valid" appstreamcli validate --no-net --pedantic \
    "/usr/share/metainfo/$id.metainfo.xml"
step "it is listed as a browser" is_listed
step "a file with rules has its type" is_known_file
step "KDE has it in the share menu" is_in_the_share_menu
step "two browsers and a user" prepare || exit 1
click package
step "remove" ${family}_remove
step "nothing is left" is_gone
step "it is not listed any more" is_not_listed
step "a link opens in the browser from before" opens_in_the_browser_from_before
