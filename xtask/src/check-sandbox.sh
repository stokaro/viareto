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
probe_folder=
trap 'cleanup' EXIT
cleanup() {
    if [[ -d $work/Browser.app ]]; then
        /usr/bin/pkill -f "^$work/Browser.app/Contents/MacOS/" || true
        "$register" -u "$work/Browser.app" || true
    fi
    if [[ -n $data ]]; then rm -rf "$data"; fi
    if [[ -n $probe_folder ]]; then rm -rf "$probe_folder"; fi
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

# Exercise the sandbox helper as a separate test application. Only the copy
# gets the app entitlements. In the actual bundle the helper inherits them.
# An in-container directory needs no file panel or access to personal files.
probe_id=com.example.viareto.folder-test
probe_home="$HOME/Library/Containers/$probe_id/Data"
[[ ! -e "$probe_home" ]] || { echo "The probe container already exists" >&2; exit 1; }
bundle="$work/FolderTest.app"
probe="$bundle/Contents/MacOS/FolderTest"
mkdir -p "$bundle/Contents/MacOS"
cp "$app/Contents/MacOS/viareto-cli" "$probe"
info="$bundle/Contents/Info.plist"
plutil -create xml1 "$info"
plutil -insert CFBundleIdentifier -string "$probe_id" "$info"
plutil -insert CFBundleExecutable -string FolderTest "$info"
plutil -insert CFBundlePackageType -string APPL "$info"
codesign --force --sign - --entitlements apps/viareto/macos/Sandbox.entitlements "$bundle"
codesign --verify --strict "$bundle"
"$probe" --version
[[ -d "$probe_home" ]] || { echo "No probe container" >&2; exit 1; }
probe_folder=$(mktemp -d "$probe_home/ViaretoProbe.XXXXXX")
chosen="$probe_folder/Chosen Folder"
local_data="$probe_folder/Local"
mkdir "$chosen" "$local_data"
export VIARETO_DATA_DIR=$local_data
echo '{"schema_version":1,"alternative":{"type":"browser","browser":"com.example.other"}}' >"$local_data/settings.json"
"$probe" settings folder "$chosen"
jq -e '.grant | type == "string" and length > 0' "$local_data/shared.json" >/dev/null
cp "$chosen/viareto.json" "$work/before"
"$probe" alternative set --prompt
"$probe" settings folder --json | jq -e '.problem == null' >/dev/null
if cmp -s "$work/before" "$chosen/viareto.json"; then
    echo "The new process did not update the folder" >&2
    exit 1
fi
jq -e 'has("grant") | not' "$chosen/viareto.json" >/dev/null
"$probe" settings export | jq -e '.alternative.type == "prompt" and (has("grant") | not)' >/dev/null
# A bookmark can follow a move. A second folder can also take its
# place. Keep changes local until the user chooses the folder again.
mv "$chosen" "$chosen.moved"
mkdir "$chosen"
cp "$chosen.moved/viareto.json" "$work/current"
"$probe" primary set --prompt
"$probe" settings folder --json | jq -e '.problem | type == "string" and length > 0' >/dev/null
"$probe" settings export | jq -e '.primary.type == "prompt" and .alternative.type == "prompt"' >/dev/null
cmp "$work/current" "$chosen.moved/viareto.json"
[[ ! -e "$chosen/viareto.json" ]]
echo "Both folders were left alone. Local settings still work."
"$probe" settings folder --off
[[ ! -e "$local_data/shared.json" && -f "$local_data/settings.json" ]]
jq -e 'has("grant") | not' "$local_data/settings.json" >/dev/null
echo "Another process reopened the settings folder. The grant stayed local and was removed."
