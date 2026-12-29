#!/bin/bash
# Called at the workspace root with a bundle and, only in Captures, a folder
# for pictures. Plain lookups set preferences only for the test client.
set -euo pipefail

flags=(-warnings-as-errors)
location=Contents/Extensions/ViaretoShortcuts.appex/Contents
if [[ $1 = --hosted ]]; then
    flags+=(-D VIARETO_HOSTED)
    location=Contents
    shift
fi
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
original=
# AppKit prepares the menu's material and text separately. Overriding the
# window after the menu opens can change the material alone. Use the actual
# session setting on the disposable Mac, before starting the test editor.
appearance() {
    local command
    case $1 in
        read) command="get dark mode" ;;
        true|false) command="set dark mode to $1" ;;
        *) return 1 ;;
    esac
    osascript -e 'with timeout of 8 seconds' \
        -e "tell application \"System Events\" to tell appearance preferences to $command" \
        -e 'end timeout'
}
clean() {
    if [[ -n $original ]]; then
        appearance "$original" >/dev/null || echo "Could not restore the appearance" >&2
    fi
    if [[ -n $changed ]]; then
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
resources=$app/$location/Resources
for language in en ru; do
    cp "$resources/$language.lproj/Localizable.strings" "$host/Resources/$language.lproj/"
done
xcrun swiftc -parse-as-library -target "$(uname -m)-apple-macosx13.0" "${flags[@]}" \
    crates/platform-macos/shortcuts/{Actions,Application,Browsers,FocusFilter}.swift \
    xtask/src/check-apple-strings.swift xtask/src/check-handover.swift -o "$tool"
# Bundle lookups follow the language list. A LocalizedStringResource also
# carries a locale, which can still be the runner's default on macOS 15.
# Set both on this client only. Hindi should fall back to English.
"$tool" "$app" en --check -AppleLanguages '("en")' -AppleLocale en_US
"$tool" "$app" ru --check -AppleLanguages '("ru-RU", "en")' -AppleLocale ru_RU
"$tool" "$app" en --check -AppleLanguages '("hi-IN")' -AppleLocale hi_IN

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
    # runner's original language list on every exit.
    defaults read -g AppleLanguages >"$work/languages" 2>/dev/null || : >"$work/languages"
    state=$(appearance read)
    [[ $state = true || $state = false ]] || exit 1
    original=$state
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
            "$installed" "$1" "$file" -NSDebugServices com.stokaro.viareto \
            -AppleLanguages "$2" -AppleLocale "$3"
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
        locale_id=en_US
        if [[ $language = ru ]]; then locale_id=ru_RU; fi
        defaults write -g AppleLanguages -array "$language"
        changed=1
        if [[ -x $agent ]]; then
            "$agent" -update
            "$agent" "$language"
            "$agent" -dump 2>&1 | grep -i viareto >&2 || echo "No cached Viareto services" >&2
        fi
        for look in light dark; do
            dark=false
            if [[ $look = dark ]]; then dark=true; fi
            appearance "$dark" >/dev/null
            [[ $(appearance read) = "$dark" ]]
            show "$language" "(\"$language\")" "$locale_id"
        done
    done
    exit "$failed"
fi
