#!/bin/bash
# Called from the workspace root. Compare what macOS sees in each signature
# with the complete property list, including any unexpected entitlements.
set -euo pipefail

app=$1
# The package for the store can have identifiers beside these rights.
folder=${2:-}
inside=$app/Contents
rights() {
    local expected actual file="apps/viareto/macos/$2.entitlements"
    if [[ -n $folder && -n ${3:-} ]]; then file="$folder/$3.entitlements"; fi
    expected=$(/usr/bin/plutil -convert xml1 -o - "$file")
    actual=$(/usr/bin/codesign --display --xml --entitlements - "$1" | /usr/bin/plutil -convert xml1 -o - -- -)
    if [[ $actual != "$expected" ]]; then
        echo "Unexpected entitlements on $1" >&2
        exit 1
    fi
    echo "Verified $2 entitlements on $1"
}

/usr/bin/codesign --verify --deep --strict "$app"
# Read the installed identities after signing. The CLI has the same
# deployment target as the app and no bundle of its own.
identity() {
    local bundle=$1 expected=$2 plist identifier minimum signed
    plist="$bundle/Contents/Info.plist"
    identifier=$(plutil -extract CFBundleIdentifier raw -o - "$plist")
    minimum=$(plutil -extract LSMinimumSystemVersion raw -o - "$plist")
    signed=$(codesign --display --verbose=2 "$bundle" 2>&1 | sed -n 's/^Identifier=//p')
    if [[ $identifier != "$expected" || $signed != "$expected" || $minimum != 13.0 ]]; then
        echo "Expected $expected on macOS 13.0 in $bundle, found $identifier ($signed) on $minimum" >&2
        exit 1
    fi
}
identity "$app" com.stokaro.viareto
identity "$inside/PlugIns/ViaretoSafari.appex" com.stokaro.viareto.safari
identity "$inside/PlugIns/ViaretoShare.appex" com.stokaro.viareto.share
for program in "$inside"/MacOS/{viareto,viareto-cli} \
    "$inside/PlugIns/ViaretoSafari.appex/Contents/MacOS/ViaretoSafari" \
    "$inside/PlugIns/ViaretoShare.appex/Contents/MacOS/ViaretoShare"; do
    minimum=$(xcrun vtool -show-build "$program" | awk '$1 == "minos" {print $2}' | sort -u)
    if [[ $minimum != 13.0 ]]; then
        echo "Expected a macOS 13.0 executable at $program, found $minimum" >&2
        exit 1
    fi
done
echo "Verified the store identifiers and the macOS 13.0 minimum."
# The App Store updates this edition. Only the direct download has an updater.
if [[ -n $(find "$app" -iname '*sparkle*') ]] || grep -q '<key>SU' "$inside/Info.plist" ||
    LC_ALL=C grep -aFq -e ViaretoUpdates -e "updates-automatic =" "$inside/MacOS/viareto"; then
    echo "An updater is in the edition for the store" >&2
    exit 1
fi
for language in en ru; do
    for name in ServicesMenu Localizable; do
        table=$inside/Resources/$language.lproj/$name.strings
        [[ -s $table ]]
        /usr/bin/plutil -lint "$table"
    done
done
# App Intents is available at the application minimum. The helper is an ordinary CLI.
for architecture in $(/usr/bin/lipo -archs "$inside/MacOS/viareto"); do
    xcrun otool -arch "$architecture" -l "$inside/MacOS/viareto" | awk '
    $1 == "cmd" { load = $2 }
    $1 == "name" && $2 ~ /\/AppIntents\.framework\// {
        if (load == "LC_LOAD_DYLIB") strong++
        else unexpected++
    }
    END { exit !(strong == 1 && unexpected == 0) }
    '
done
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
rights "$app" Sandbox Sandbox
rights "$inside/MacOS/viareto-cli" Helper
rights "$inside/PlugIns/ViaretoSafari.appex" Extension Safari
rights "$inside/PlugIns/ViaretoShare.appex" Extension Share
if [[ -e "$inside/Extensions/ViaretoShortcuts.appex" ]]; then
    echo "The sandbox must host its own actions without an extension" >&2
    exit 1
fi
