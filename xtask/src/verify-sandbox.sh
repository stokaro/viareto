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
    for name in ServicesMenu Localizable; do
        table=$inside/Resources/$language.lproj/$name.strings
        [[ -s $table ]]
        /usr/bin/plutil -lint "$table"
    done
done
# macOS 12 must still be able to launch the program without App Intents.
# Only the application links the actions. The helper is an ordinary CLI.
xcrun otool -l "$inside/MacOS/viareto" | awk '
    $1 == "cmd" { load = $2 }
    $1 == "name" && $2 ~ /\/AppIntents\.framework\// {
        if (load == "LC_LOAD_WEAK_DYLIB") weak++
        else strong++
    }
    END { exit !(weak == 1 && strong == 0) }
'
if xcrun otool -L "$inside/MacOS/viareto-cli" | grep -F '/AppIntents.framework/'; then
    echo "The helper must not link App Intents" >&2
    exit 1
fi
metadata=$inside/Resources/Metadata.appintents/extract.actionsdata
for part in actions entities; do
    names=$(plutil -extract "$part" raw -o - "$metadata")
    if [[ $part == actions ]]; then
        expected="CleanLinks GetAlternativeBrowser GetPrimaryBrowser OpenLinks PrimaryBrowserInFocus"
        expected+=" ReadContext SetAlternativeBrowser SetPrimaryBrowser StartAlternativeBrowser"
        expected+=" StartBrowser StartPrimaryBrowser"
    else
        expected="Browser LinkContext"
    fi
    actual=$(LC_ALL=C sort <<<"$names" | paste -sd ' ' -)
    if [[ $actual != "$expected" ]]; then
        echo "Unexpected $part in the sandbox application: $actual" >&2
        exit 1
    fi
    while IFS= read -r name; do
        key=$part.$name.availabilityAnnotations.LNPlatformNameMACOS.introducedVersion
        version=$(plutil -extract "$key" raw -o - "$metadata")
        if [[ $version != 13 ]]; then
            echo "Unexpected minimum for $name: $version" >&2
            exit 1
        fi
    done <<<"$names"
done
rights "$app" Sandbox
rights "$inside/MacOS/viareto-cli" Helper
rights "$inside/PlugIns/ViaretoSafari.appex" Extension
rights "$inside/PlugIns/ViaretoShare.appex" Extension
if [[ -e "$inside/Extensions/ViaretoShortcuts.appex" ]]; then
    echo "The sandbox must host its own actions without an extension" >&2
    exit 1
fi
