#!/bin/bash
# A disposable macOS runner. Never install a test handler on a user's desktop.
set -euo pipefail

if [[ ${RUNNER_OS:-} != macOS || ${RUNNER_ENVIRONMENT:-} != github-hosted || ${VIARETO_TEST_SCREEN:-} != 1 ]]; then
    echo "The sandbox link test needs an unused GitHub-hosted Mac." >&2
    exit 1
fi

unset VIARETO_DATA_DIR
app=$1
program=$app/Contents/MacOS/viareto
"$program" --version | grep -F 'Viareto '
# The application must actually have acquired its own container.
home="$HOME/Library/Containers/com.stokaro.viareto/Data"
[[ -d $home ]] || { echo "No App Sandbox container" >&2; exit 1; }

# Put the test browser where an application in the sandbox can see its bundle.
work=$(mktemp -d "/Applications/ViaretoSandbox.XXXXXX")
data=
trap 'cleanup' EXIT
cleanup() {
    if [[ -d $work/Browser.app ]]; then
        /usr/bin/pkill -f "^$work/Browser.app/Contents/MacOS/" || true
        "$register" -u "$work/Browser.app" || true
    fi
    if [[ -n $data ]]; then rm -rf "$data"; fi
    rm -rf "$work"
}
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
# Use the actual default path. Never take over an existing set of data.
support="$home/Library/Application Support"
mkdir -p "$support"
mkdir "$support/Viareto"
data="$support/Viareto"
browser=$work/Browser.app
identifier=com.example.viareto.sandbox-browser
cat >"$work/browser.applescript" <<END
on open location link
    do shell script "echo " & quoted form of link & " >> '$work/links'"
end open location
END
osacompile -s -o "$browser" "$work/browser.applescript"
info=$browser/Contents/Info.plist
plutil -replace CFBundleIdentifier -string "$identifier" "$info"
plutil -replace LSUIElement -bool true "$info"
plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$info"
codesign --force --sign - "$browser"
"$register" -f "$browser"

# A saved rule with a profile from another edition must report the problem
# and still deliver the link exactly once.
cat >"$data/settings.json" <<END
{
  "schema_version": 1,
  "primary": { "type": "browser", "browser": "$identifier" },
  "links": { "expand": false },
  "history": { "keep": true },
  "rules": [{
    "id": "stale", "name": "Old profile",
    "matchers": [{ "type": "domain", "values": ["saved.example"] }],
    "target": { "type": "browser", "browser": "$identifier", "profile": "OldProfile" }
  }]
}
END
first=https://plain.example/one
second=https://saved.example/two
printf '%s\n' "$first" "$second" >"$work/expected"
send() {
    "$program" "$1" || return 1
    for _ in {1..100}; do
        if grep -qxF "$1" "$work/links" 2>/dev/null; then return; fi
        sleep 0.2
    done
    echo "The test browser did not receive $1" >&2
    return 1
}
send "$first"
send "$second" 2>"$work/notice" || { cat "$work/notice"; exit 1; }
grep -F 'OldProfile' "$work/notice"
grep -qF "$first" "$data/history.json"
grep -qF "$second" "$data/history.json"
sleep 1
diff -u "$work/expected" "$work/links"
echo "The sandboxed application opened both links once and reported the unavailable profile."
