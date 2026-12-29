#!/bin/bash
# Called at the workspace root with a bundle and, only in Captures, a folder
# for pictures. Language preferences apply to the helper process alone.
set -euo pipefail

app=$1
pictures=${2:-}
work=$(mktemp -d)
host=$work/Lookup.app/Contents
tool=$host/MacOS/Check
plist=$host/Info.plist
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
installed=
clean() {
    if [[ -n $installed ]]; then
        "$register" -u "$installed" || true
        rm -rf "$installed"
    fi
    rm -rf "$work"
}
trap clean EXIT
if [[ -n $pictures ]]; then
    [[ ${RUNNER_ENVIRONMENT:-} = github-hosted && ${RUNNER_OS:-} = macOS &&
        ${VIARETO_TEST_SCREEN:-} = 1 ]] || {
        echo "The Services menu needs a disposable picture runner" >&2
        exit 1
    }
fi

mkdir -p "$host/MacOS" "$host/Resources/en.lproj" "$host/Resources/ru.lproj"
plutil -create xml1 "$plist"
plutil -insert CFBundleDevelopmentRegion -string en "$plist"
plutil -insert CFBundleLocalizations -json '["en","ru"]' "$plist"
plutil -insert CFBundleAllowMixedLocalizations -bool YES "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleIdentifier -string com.example.viareto.testlookup "$plist"
plutil -insert CFBundleExecutable -string Check "$plist"
resources=$app/Contents/Extensions/ViaretoShortcuts.appex/Contents/Resources
for language in en ru; do
    cp "$resources/$language.lproj/Localizable.strings" "$host/Resources/$language.lproj/"
done
xcrun swiftc -parse-as-library -target "$(uname -m)-apple-macosx14.0" -warnings-as-errors \
    crates/platform-macos/shortcuts/{Actions,Application,Browsers,FocusFilter}.swift \
    xtask/src/check-apple-strings.swift -o "$tool"
"$tool" "$app" en --check -AppleLanguages '("en")'
"$tool" "$app" ru --check -AppleLanguages '("ru-RU", "en")'
"$tool" "$app" en --check -AppleLanguages '("hi-IN")'

if [[ -n $pictures ]]; then
    mkdir -p "$pictures"
    # Only claim a fresh path. Keep the bundle directly in Applications so
    # the system's Services scan finds it even on a newly provisioned Mac.
    destination=/Applications/Viareto.app
    mkdir "$destination"
    installed=$destination
    ditto "$app" "$installed"
    "$register" -f "$installed"
    # The Services agent loads localizations on demand, independently of
    # Launch Services. Ask it to scan both languages before opening a menu.
    agent=/System/Library/CoreServices/pbs
    if [[ -x $agent ]]; then
        "$agent" -update en ru
        "$agent" -dump 2>&1 | grep -i viareto >&2 || echo "No cached Viareto services" >&2
    fi
    for look in light dark; do
        "$tool" "$installed" en "$pictures/macos-services-en-$look.png" \
            -NSDebugServices com.stokaro.viareto -AppleLanguages '("en")'
        "$tool" "$installed" ru "$pictures/macos-services-ru-$look.png" \
            -NSDebugServices com.stokaro.viareto -AppleLanguages '("ru-RU", "en")'
    done
fi
