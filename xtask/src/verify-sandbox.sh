#!/bin/bash
# Called from the workspace root. Compare what macOS sees in each signature
# with the complete property list, including any unexpected entitlements.
set -euo pipefail

app=$1
inside=$app/Contents
rights() {
    local expected actual
    expected=$(/usr/bin/plutil -convert xml1 -o - "apps/viareto/macos/$2.entitlements")
    actual=$(/usr/bin/codesign --display --xml --entitlements - "$1" | /usr/bin/plutil -convert xml1 -o - -- -)
    if [[ $actual != "$expected" ]]; then
        echo "Unexpected entitlements on $1" >&2
        exit 1
    fi
    echo "Verified $2 entitlements on $1"
}

/usr/bin/codesign --verify --deep --strict "$app"
for language in en ru; do
    table=$inside/Resources/$language.lproj/ServicesMenu.strings
    [[ -s $table ]]
    /usr/bin/plutil -lint "$table"
done
rights "$app" Sandbox
rights "$inside/MacOS/viareto-cli" Helper
rights "$inside/PlugIns/ViaretoSafari.appex" Extension
rights "$inside/PlugIns/ViaretoShare.appex" Extension
if [[ -e "$inside/Extensions/ViaretoShortcuts.appex" ]]; then
    echo "Shortcuts still points to the ordinary application" >&2
    exit 1
fi
