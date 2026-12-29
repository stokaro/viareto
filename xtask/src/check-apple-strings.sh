#!/bin/bash
# Called at the workspace root with a bundle and, only in Captures, a folder
# for pictures. Plain lookups set preferences only for the test client.
set -euo pipefail

app=$1
pictures=${2:-}
work=$(mktemp -d)
host=$work/Lookup.app/Contents
tool=$host/MacOS/Check
plist=$host/Info.plist
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
installed=
client=
agent=/System/Library/CoreServices/pbs
changed=
light() {
    if defaults read -g AppleInterfaceStyle >/dev/null 2>&1; then
        defaults delete -g AppleInterfaceStyle
    fi
}
clean() {
    if [[ -n $changed ]]; then
        if [[ -s $work/appearance ]]; then
            defaults write -g AppleInterfaceStyle -string "$(cat "$work/appearance")"
        else
            light
        fi
        if [[ -s $work/languages ]]; then
            defaults write -g AppleLanguages "$(cat "$work/languages")"
        else
            defaults delete -g AppleLanguages
        fi
    fi
    if [[ -n $client ]]; then
        "$register" -u "$client" || true
    fi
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
xcrun swiftc -parse-as-library -target "$(uname -m)-apple-macosx13.0" -warnings-as-errors \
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
    # The system Services agent has its own language preference. Changing
    # just the client leaves applications' commands in the system language.
    # This branch runs only on the disposable macOS runner. Restore that
    # runner's original language list and appearance on every exit.
    defaults read -g AppleInterfaceStyle >"$work/appearance" 2>/dev/null || : >"$work/appearance"
    defaults read -g AppleLanguages >"$work/languages" 2>/dev/null || : >"$work/languages"
    # Launch Services brings the client to the foreground. An executable
    # run from the CI shell may never get a key window or a first responder.
    pictures=$(cd "$pictures" && pwd -P)
    codesign --force --sign - "$work/Lookup.app"
    client=$work/Lookup.app
    show() {
        local file="$pictures/macos-services-$1-$look.png"
        local log="$work/$1-$look"
        /usr/bin/open -n -W --stdout "$log.out" --stderr "$log.err" \
            --env "RUNNER_ENVIRONMENT=$RUNNER_ENVIRONMENT" --env "RUNNER_OS=$RUNNER_OS" \
            --env "VIARETO_TEST_SCREEN=$VIARETO_TEST_SCREEN" "$client" --args \
            "$installed" "$1" "$file" -NSDebugServices com.stokaro.viareto -AppleLanguages "$2"
        if [[ ! -s $file ]] || ! grep -Fxq "$file" "$log.out"; then
            cat "$log.out" "$log.err" >&2
            failed=1
        else
            # xtask adds each reported picture to the manifest.
            echo "$file"
        fi
    }
    failed=0
    for language in en ru; do
        defaults write -g AppleLanguages -array "$language"
        changed=1
        if [[ -x $agent ]]; then
            "$agent" -update
            "$agent" "$language"
            "$agent" -dump 2>&1 | grep -i viareto >&2 || echo "No cached Viareto services" >&2
        fi
        # The menu uses the system's appearance when its window is created.
        # Launch a fresh client after each change.
        for look in light dark; do
            if [[ $look = dark ]]; then
                defaults write -g AppleInterfaceStyle -string Dark
            else
                light
            fi
            show "$language" "(\"$language\")"
        done
    done
    exit "$failed"
fi
